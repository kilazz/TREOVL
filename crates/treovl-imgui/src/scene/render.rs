//! GPU render path and texture presentation.
use super::*;

impl SceneRenderer {
    pub fn render(&mut self, _device: &wgpu::Device, _queue: &wgpu::Queue, delta: f32) {
        if self.playing {
            self.time = (self.time + delta) % self.duration;
            self.dirty = true;
        }
        self.refresh_actor_animations();
        // The original renderer reads every frame back to CPU (RgbaBuffer).
        // Idle frames reuse the previous GPU texture instead of paying that cost.
        if !self.dirty {
            return;
        }
        // The water clock advances with every redrawn frame, so the surface
        // moves while the view changes and costs nothing while it is idle.
        self.water_time += delta.max(0.0);
        self.dirty = false;
        let (w, h) = (self.width, self.height);
        self.ensure_texture();
        // Skin matrices are stored in one shared palette buffer. For composite
        // characters each part gets its own slot range, with its joints remapped
        // by name into that range (the renderer only has one BonesUniform).
        let anim_bones: &[ObjectBone] = if self.rig_bones.is_empty() {
            &self.mesh_palette
        } else {
            &self.rig_bones
        };
        let single_remap = self
            .mesh
            .as_ref()
            .and_then(|m| remap_bones(&self.mesh_palette, &m.bones, 0));

        // Every level part stays in the upload (stable batch cache) and is
        // only skipped at draw time when culled.
        let level_visibility: Vec<bool> = self
            .level_parts
            .iter()
            .map(|part| self.level_part_visible(part))
            .collect();
        let has_parts = self.parts.iter().any(|p| p.enabled) || !self.level_parts.is_empty();
        let mut part_mats: Option<Vec<glam::Mat4>> = None;
        let mut part_remaps: Vec<Option<Vec<u16>>> = Vec::new();
        let mut part_meshes: Vec<&RenderSubmesh> = Vec::new();
        let mut part_blends: Vec<bool> = Vec::new();
        let mut part_waters: Vec<bool> = Vec::new();
        let mut part_transforms: Vec<glam::Mat4> = Vec::new();
        let mut part_visible: Vec<bool> = Vec::new();
        if has_parts
            && self.skinning
            && let Some((matrices, remaps)) = self.geometry_palette()
        {
            // Geometry-loaded characters skip the NLA evaluation: their
            // palette is `inverseBind * geometry pose` in shader space.
            part_mats = Some(matrices);
            part_remaps = remaps.into_iter().map(Some).collect();
            part_meshes = self
                .parts
                .iter()
                .filter(|part| part.enabled)
                .map(|part| &part.mesh)
                .collect();
            part_blends = vec![false; part_meshes.len()];
            part_waters = vec![false; part_meshes.len()];
            part_transforms = vec![glam::Mat4::IDENTITY; part_meshes.len()];
            part_visible = vec![true; part_meshes.len()];
        } else if has_parts && self.skinning && !anim_bones.is_empty() {
            let mut mats = Vec::new();
            // A part whose bones are not named by any active clip would stay
            // in bind pose while the body animates (typical for a separate
            // face mesh when no FaceFX track exists). Such parts follow the
            // matching body bone rigidly instead.
            let animated_names: std::collections::HashSet<String> = self
                .tracks
                .iter()
                .filter(|t| !t.muted)
                .flat_map(|t| t.clip.iter())
                .flat_map(|c| {
                    c.bone_tracks
                        .iter()
                        .map(|b| b.bone_name.to_ascii_lowercase())
                })
                .collect();
            let mut part_slots: Vec<(usize, usize)> = Vec::new();
            for part in self.parts.iter().filter(|p| p.enabled) {
                let offset = mats.len() as u16;
                let slot_start = mats.len();
                // Clips are authored for the active character rig, so their
                // rotations must be evaluated in that rig's bind space. The
                // earlier switch to each part's own 45/56-bone rig made attach
                // bones like Back_High_Attach swing the head away. The real
                // assembly explosion was the double vertex offset in the
                // batched draw, which is fixed separately.
                let part_anim = part.rig.as_deref().unwrap_or(anim_bones);
                let pose = skinning::sample_tracks(
                    &part.mesh.bones,
                    part_anim,
                    &self.tracks,
                    self.time,
                    self.root_motion,
                );
                let slot_end = mats.len();
                mats.extend(pose.matrices);
                part_slots.push((slot_start, slot_end));
                part_remaps.push(remap_bones(&part.mesh.bones, &part.mesh.bones, offset));
                part_meshes.push(&part.mesh);
                part_blends.push(false);
                part_waters.push(false);
                part_transforms.push(glam::Mat4::IDENTITY);
                part_visible.push(true);
            }
            // Parts with no clip of their own (a face mesh while only the
            // body clip is active) copy each bone matrix from the same-named
            // bone of the body part. A single rigid attach used to grab the
            // first matching bone, often Back_High_Attach instead of Head,
            // which parked the face away from the body.
            let body_mesh = self.parts.iter().find(|p| p.enabled).map(|p| &p.mesh);
            if let (Some(body), Some(&(body_start, _))) = (body_mesh, part_slots.first()) {
                for (index, part) in self.parts.iter().filter(|p| p.enabled).enumerate() {
                    let has_own_anim = part
                        .mesh
                        .bones
                        .iter()
                        .any(|b| animated_names.contains(&b.name.to_ascii_lowercase()));
                    if has_own_anim {
                        continue;
                    }
                    let (start, _) = part_slots[index];
                    for (bone_index, bone) in part.mesh.bones.iter().enumerate() {
                        let key = bone.name.to_ascii_lowercase();
                        if let Some(body_index) = body
                            .bones
                            .iter()
                            .position(|b| b.name.to_ascii_lowercase() == key)
                            && start + bone_index < mats.len()
                            && body_start + body_index < mats.len()
                        {
                            mats[start + bone_index] = mats[body_start + body_index];
                        }
                    }
                }
            }
            for (part, visible) in self.level_parts.iter().zip(&level_visibility) {
                let offset = mats.len() as u16;
                if part.world_matrices.len() == part.mesh.bones.len() {
                    mats.extend_from_slice(&part.world_matrices);
                } else {
                    mats.extend(vec![glam::Mat4::IDENTITY; part.mesh.bones.len()]);
                }
                part_remaps.push(remap_bones(&part.mesh.bones, &part.mesh.bones, offset));
                part_meshes.push(&part.mesh);
                part_blends.push(part.blend);
                part_waters.push(part.water);
                part_transforms.push(part.edit_transform);
                part_visible.push(*visible);
            }
            part_mats = Some(mats);
        } else if has_parts {
            for part in self.parts.iter().filter(|p| p.enabled) {
                part_remaps.push(remap_bones(&part.mesh.bones, &part.mesh.bones, 0));
                part_meshes.push(&part.mesh);
                part_blends.push(false);
                part_waters.push(false);
                part_transforms.push(glam::Mat4::IDENTITY);
                part_visible.push(true);
                part_visible.push(true);
            }
            for (part, visible) in self.level_parts.iter().zip(&level_visibility) {
                part_remaps.push(remap_bones(&part.mesh.bones, &part.mesh.bones, 0));
                part_meshes.push(&part.mesh);
                part_blends.push(part.blend);
                part_waters.push(part.water);
                part_transforms.push(part.edit_transform);
                part_visible.push(*visible);
            }
        }
        // Build SubmeshDrawData from the character stack or the single mesh.
        let sub: Vec<SubmeshDrawData> = if !self.show_mesh {
            Vec::new()
        } else if has_parts {
            part_meshes
                .iter()
                .enumerate()
                .map(|(idx, m)| SubmeshDrawData {
                    positions: &m.rest_positions,
                    indices: &m.indices,
                    normals: &m.rest_normals,
                    tangents: &m.rest_tangents,
                    uvs: &m.uvs,
                    joints: &m.joints,
                    weights: &m.weights,
                    has_skin_data: m.has_skin_data,
                    is_terrain: m.is_terrain,
                    joint_remap: part_remaps[idx].as_deref(),
                    texture: m.texture.as_ref().map(|t| treovl_render::TextureData {
                        width: t.0,
                        height: t.1,
                        rgba: &t.2,
                    }),
                    mask_texture: m.mask_texture.as_ref().map(|t| treovl_render::TextureData {
                        width: t.0,
                        height: t.1,
                        rgba: &t.2,
                    }),
                    normal_texture: m
                        .normal_texture
                        .as_ref()
                        .map(|t| treovl_render::TextureData {
                            width: t.0,
                            height: t.1,
                            rgba: &t.2,
                        }),
                    blend: part_blends.get(idx).copied().unwrap_or(false)
                        || m.alpha_mode == treovl_core::engine::project::types::AlphaMode::Blend,
                    water: part_waters.get(idx).copied().unwrap_or(false),
                    transform: part_transforms
                        .get(idx)
                        .copied()
                        .unwrap_or(glam::Mat4::IDENTITY),
                    visible: part_visible.get(idx).copied().unwrap_or(true),
                    cutout: m.alpha_mode == treovl_core::engine::project::types::AlphaMode::Cutout,
                    colors: &m.colors,
                })
                .collect()
        } else if let Some(m) = &self.mesh {
            vec![SubmeshDrawData {
                positions: &m.positions,
                indices: &m.indices,
                normals: &m.normals,
                tangents: &m.tangents,
                uvs: &m.uvs,
                joints: &m.joints,
                weights: &m.weights,
                has_skin_data: m.is_skinned,
                is_terrain: false,
                joint_remap: single_remap.as_deref(),
                texture: self
                    .diffuse_tex
                    .as_ref()
                    .map(|t| treovl_render::TextureData {
                        width: t.width,
                        height: t.height,
                        rgba: &t.rgba,
                    }),
                mask_texture: self.mask_tex.as_ref().map(|t| treovl_render::TextureData {
                    width: t.width,
                    height: t.height,
                    rgba: &t.rgba,
                }),
                normal_texture: self
                    .normal_tex
                    .as_ref()
                    .map(|t| treovl_render::TextureData {
                        width: t.width,
                        height: t.height,
                        rgba: &t.rgba,
                    }),
                blend: false,
                water: false,
                visible: true,
                cutout: false,
                colors: &[],
                transform: glam::Mat4::IDENTITY,
            }]
        } else {
            Vec::new()
        };

        // Skin evaluation and skeleton overlay are handled by a pure module.
        let frame = skinning::evaluate(
            &self.mesh_palette,
            &self.rig_bones,
            &self.tracks,
            self.time,
            self.root_motion,
            self.show_bones && self.show_skeleton,
            self.skeleton_target,
        );
        let mut lines = frame.lines;
        if self.show_bones && self.show_skeleton {
            lines.extend(self.geometry_bone_lines());
        }
        lines.extend(self.collision_overlay_lines());
        lines.extend(self.level_overlay_lines());
        // With Skin OFF the mesh must stay in its authored bind pose. Passing
        // the clip matrices anyway (even with a "no remap" composite) explodes
        // the parts, because their joints address a different palette.
        let skin_matrices = if self.skinning {
            part_mats.unwrap_or(frame.matrices)
        } else {
            Vec::new()
        };
        self.bone_labels_world = frame.bone_world;
        // Animate the real VFX emitters on the GPU billboard pass. Each emitter
        // contributes six particles with deterministic radial drift and fade.
        let particle_time = self.time;
        let particles: Vec<treovl_render::ParticleData> = self
            .level_parts
            .iter()
            .filter_map(|part| part.vfx)
            .flat_map(|emitter| {
                (0..6).map(move |index| {
                    let phase = (particle_time / emitter.lifetime + index as f32 / 6.0) % 1.0;
                    let angle = index as f32 * std::f32::consts::TAU / 6.0;
                    let drift = phase * emitter.speed * emitter.lifetime;
                    let fade = 1.0 - phase;
                    treovl_render::ParticleData {
                        position: [
                            emitter.center[0] + angle.cos() * drift,
                            emitter.center[1] + angle.sin() * drift,
                            emitter.center[2] + phase * emitter.speed * 0.5,
                        ],
                        color: [
                            emitter.color[0],
                            emitter.color[1],
                            emitter.color[2],
                            emitter.color[3] * fade,
                        ],
                        size: emitter.size * (0.4 + 0.6 * phase),
                    }
                })
            })
            .collect();
        self.renderer.set_particles(&particles);
        let opts = self.render_options(w, h);
        // Direct GPU path: the renderer draws straight into the offscreen
        // texture that ImGui displays. No staging buffer / CPU readback.
        let view = self.texture_view.clone();
        self.renderer
            .render_to_view(&sub, &lines, &skin_matrices, opts, &self.camera, &view);
    }

    pub fn color_view(&self) -> wgpu::TextureView {
        self.texture_view.clone()
    }
}
