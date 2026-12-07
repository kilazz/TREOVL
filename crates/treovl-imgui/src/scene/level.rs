//! Level instances and actor animation matrices.
use super::*;

pub(crate) fn actor_world_matrices(part: &LevelPart, time: f32) -> Vec<glam::Mat4> {
    let Some(clip) = part.clip.as_ref() else {
        return Vec::new();
    };
    let local =
        compute_skinning_matrices(&part.mesh.bones, &part.mesh.bones, clip, time, false).matrices;
    let face = part.face_clip.as_ref().map(|face_clip| {
        compute_skinning_matrices(&part.mesh.bones, &part.mesh.bones, face_clip, time, false)
            .matrices
    });
    let animated_face: std::collections::HashSet<String> = part
        .face_clip
        .iter()
        .flat_map(|clip| clip.bone_tracks.iter())
        .map(|track| track.bone_name.to_ascii_lowercase())
        .collect();
    let inverse = part.instance.inverse();
    local
        .iter()
        .enumerate()
        .map(|(index, matrix)| {
            let face_matrix =
                face.as_ref()
                    .and_then(|matrices| matrices.get(index))
                    .filter(|_| {
                        part.mesh.bones.get(index).is_some_and(|bone| {
                            animated_face.contains(&bone.name.to_ascii_lowercase())
                        })
                    })
                    .copied();
            part.instance * face_matrix.unwrap_or(*matrix) * inverse
        })
        .collect()
}

impl SceneRenderer {
    pub fn set_level_waypoints(&mut self, points: Vec<[f32; 3]>) {
        self.level_waypoints = points;
        self.dirty = true;
    }

    pub fn set_level_lights(&mut self, lights: Vec<LevelLight>) {
        self.level_lights = lights;
        self.dirty = true;
    }

    /// Stands the orbit camera in a cutscene camera: the eye at `position`
    /// looking along `forward` (the orbit centre stays `distance` ahead).
    pub fn look_through_camera(&mut self, position: [f32; 3], forward: [f32; 3]) {
        let f = glam::Vec3::from_array(forward);
        if f.length_squared() < 1e-8 {
            return;
        }
        let f = f.normalize();
        let distance = self.camera.distance.clamp(1.0, 200.0);
        self.camera.target = treovl_core::engine::math::Vector3 {
            x: position[0] + f.x * distance,
            y: position[1] + f.y * distance,
            z: position[2] + f.z * distance,
        };
        self.camera.pitch = (-f.y).clamp(-1.0, 1.0).asin();
        self.camera.yaw = (-f.x).atan2(-f.z);
        self.camera.distance = distance;
        self.dirty = true;
    }

    /// Applies the environment influencer zones of the loaded level.
    pub fn set_level_zones(&mut self, zones: Vec<LevelZone>) {
        self.level_zones = zones;
        self.dirty = true;
    }

    /// Cutscene camera markers to draw in the viewport.
    pub fn set_level_cameras(&mut self, cameras: Vec<([f32; 3], [f32; 3])>) {
        self.level_cameras = cameras;
        self.dirty = true;
    }

    /// Eye position of the orbit camera in world space.
    pub(crate) fn camera_eye(&self) -> [f32; 3] {
        let center = glam::Vec3::new(
            self.camera.target.x,
            self.camera.target.y,
            self.camera.target.z,
        );
        let (yaw, pitch, distance) = (self.camera.yaw, self.camera.pitch, self.camera.distance);
        let eye = center
            + glam::Vec3::new(
                yaw.sin() * pitch.cos() * distance,
                pitch.sin() * distance,
                yaw.cos() * pitch.cos() * distance,
            );
        [eye.x, eye.y, eye.z]
    }

    /// The environment active at the camera: the innermost influencer zone it
    /// stands in, else the map's own preset.
    pub(crate) fn active_environment(&self) -> Option<&LevelEnvironment> {
        let eye = self.camera_eye();
        let mut best: Option<(f32, &LevelEnvironment)> = None;
        for zone in &self.level_zones {
            let Some(environment) = &zone.environment else {
                continue;
            };
            if zone.range_end <= 0.0 {
                continue;
            }
            let distance = ((eye[0] - zone.position[0]).powi(2)
                + (eye[1] - zone.position[1]).powi(2)
                + (eye[2] - zone.position[2]).powi(2))
            .sqrt();
            if distance <= zone.range_end && best.is_none_or(|(best, _)| distance < best) {
                best = Some((distance, environment));
            }
        }
        best.map(|(_, environment)| environment)
            .or(self.level_environment.as_ref())
    }

    /// Registers the (entity, state) pairs a state part exists for, so a
    /// stage switch never hides an entity whose state model could not load.
    pub fn set_stage_available(&mut self, available: std::collections::HashSet<(u32, i32)>) {
        self.stage_available = available;
    }

    /// Switches the shown structure states live (no level reload).
    pub fn set_stage_pieces(&mut self, pieces: std::collections::HashMap<u32, i32>) {
        if self.stage_pieces != pieces {
            self.stage_pieces = pieces;
            self.dirty = true;
        }
    }

    /// Moves every part of one entity (compound model, state parts) by a
    /// world-space delta: baked vertices, bounds and the stored position.
    pub fn translate_entity(&mut self, entity_id: u32, delta: [f32; 3]) {
        let mut touched = false;
        for part in &mut self.level_parts {
            if part.entity_id != Some(entity_id) {
                continue;
            }
            touched = true;
            for p in &mut part.mesh.rest_positions {
                p.x += delta[0];
                p.y += delta[1];
                p.z += delta[2];
            }
            for corner in &mut part.bounds {
                for axis in 0..3 {
                    corner[axis] += delta[axis];
                }
            }
            for axis in 0..3 {
                part.position[axis] += delta[axis];
            }
        }
        if touched {
            self.dirty = true;
        }
    }

    /// World units one screen pixel covers at a world position, for dragging.
    pub(crate) fn world_units_per_pixel(&self, at: [f32; 3]) -> f32 {
        let eye = glam::Vec3::from_array(self.camera_eye());
        let distance = (glam::Vec3::from_array(at) - eye).length().max(0.1);
        let extent = 2.0 * distance * (self.camera.fov_degrees.to_radians() * 0.5).tan();
        extent / self.height.max(1) as f32
    }

    /// Turns every part of one entity around its position by `angle` radians
    /// about a world axis (0 x, 1 y, 2 z).
    pub fn rotate_entity(&mut self, entity_id: u32, axis: usize, angle: f32) {
        let axis = match axis {
            0 => glam::Vec3::X,
            1 => glam::Vec3::Y,
            _ => glam::Vec3::Z,
        };
        let rotation = glam::Quat::from_axis_angle(axis, angle);
        let mut touched = false;
        for part in &mut self.level_parts {
            if part.entity_id != Some(entity_id) {
                continue;
            }
            touched = true;
            let origin = glam::Vec3::from_array(part.position);
            let mut min = glam::Vec3::splat(f32::INFINITY);
            let mut max = glam::Vec3::splat(f32::NEG_INFINITY);
            for p in &mut part.mesh.rest_positions {
                let world = origin + rotation * (glam::Vec3::new(p.x, p.y, p.z) - origin);
                *p = treovl_core::engine::math::Vector3 {
                    x: world.x,
                    y: world.y,
                    z: world.z,
                };
                min = min.min(world);
                max = max.max(world);
            }
            for n in &mut part.mesh.rest_normals {
                let v = rotation * glam::Vec3::new(n.x, n.y, n.z);
                *n = treovl_core::engine::math::Vector3 {
                    x: v.x,
                    y: v.y,
                    z: v.z,
                };
            }
            if min.is_finite() {
                part.bounds = [[min.x, min.y, min.z], [max.x, max.y, max.z]];
            }
        }
        if touched {
            self.dirty = true;
        }
    }

    /// Applies the environment preset of the loaded level (lights, fog,
    /// background, water look).
    pub fn set_level_environment(&mut self, environment: Option<LevelEnvironment>) {
        self.level_environment = environment;
        self.dirty = true;
    }

    /// Run the GPU terrain tile bake before the next frame is drawn.
    pub fn set_terrain_gpu(
        &mut self,
        grid_w: u32,
        grid_h: u32,
        tiles: &[u32],
        atlas: &std::sync::Arc<(u32, u32, Vec<u8>)>,
        lightmap: Option<&std::sync::Arc<(u32, u32, Vec<u8>)>>,
        side_atlas: Option<&std::sync::Arc<(u32, u32, Vec<u8>)>>,
    ) {
        if let Some(lm) = lightmap {
            self.renderer.set_terrain_lightmap(lm.0, lm.1, &lm.2);
        }
        self.has_terrain_mask = lightmap.is_some();
        self.terrain_grid = Some((grid_w, grid_h));
        self.renderer.bake_terrain(treovl_render::TerrainBakeInput {
            grid_w,
            grid_h,
            tiles,
            atlas_rgba: &atlas.2,
            atlas_w: atlas.0,
            atlas_h: atlas.1,
            side: side_atlas.map(|side| &**side),
        });
        self.dirty = true;
    }

    pub fn set_level_parts(&mut self, parts: Vec<LevelPart>) {
        // A new level replaces the cached GPU textures and draw calls.
        self.renderer.reset_upload_cache();
        // Frame the whole level instead of leaving the camera at the origin
        // inside the terrain plane.
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        // The renderer's bounds stay in the raw Z-up space of the file; it
        // converts them itself for the shadow frustum.
        let mut raw_min = [f32::INFINITY; 3];
        let mut raw_max = [f32::NEG_INFINITY; 3];
        for part in &parts {
            for corner in part.bounds {
                for axis in 0..3 {
                    raw_min[axis] = raw_min[axis].min(corner[axis]);
                    raw_max[axis] = raw_max[axis].max(corner[axis]);
                }
                // Part bounds are in the raw Z-up space that the vertex shader
                // converts with (x, -z, y). The camera lives in Y-up, so convert
                // before framing.
                let world = [corner[0], -corner[2], corner[1]];
                for axis in 0..3 {
                    min[axis] = min[axis].min(world[axis]);
                    max[axis] = max[axis].max(world[axis]);
                }
            }
        }
        if min.iter().all(|v| v.is_finite()) && max.iter().all(|v| v.is_finite()) {
            // The NDC helpers read the camera target, the shadow code reads
            // these bounds in file space.
            self.bounds_min = raw_min;
            self.bounds_max = raw_max;
            let center = [
                (min[0] + max[0]) * 0.5,
                (min[1] + max[1]) * 0.5,
                (min[2] + max[2]) * 0.5,
            ];
            let radius = (0..3)
                .map(|axis| (max[axis] - min[axis]) * 0.5)
                .fold(0.0f32, f32::max);
            self.camera.target.x = center[0];
            self.camera.target.y = center[1];
            self.camera.target.z = center[2];
            self.camera.distance = (radius * 1.6).clamp(3.5, 20000.0);
        }
        crate::logs::append(
            "treovl_app.log",
            &format!(
                "CAMERA_FRAMED target={:?} dist={}",
                self.camera_target(),
                self.camera.distance
            ),
        );
        self.level_parts = parts;
        self.stage_pieces.clear();
        self.stage_available.clear();
        // A freshly opened level starts its NLA timeline at 0 with a stable
        // duration; previous scrub position and stale duration are discarded.
        self.time = 0.0;
        self.duration = 0.1;
        self.playing = false;
        self.refresh_actor_animations();
        self.dirty = true;
        self.renderer.invalidate_temporal();
    }

    pub fn clear_level_parts(&mut self) {
        self.level_parts.clear();
        self.level_waypoints.clear();
        self.level_lights.clear();
        self.level_environment = None;
        self.level_zones.clear();
        self.level_cameras.clear();
        self.dirty = true;
        self.renderer.invalidate_temporal();
    }

    pub fn level_part_count(&self) -> usize {
        self.level_parts.len()
    }

    /// Loaded scene objects for the Level Explorer list.
    pub fn level_parts(&self) -> &[super::LevelPart] {
        &self.level_parts
    }

    /// Cost of the last rendered frame (draw calls, triangles, timings).
    pub fn render_stats(&self) -> treovl_render::RenderStats {
        self.renderer.stats()
    }

    /// Refresh the world-space skin matrices of animated level actors.
    ///
    /// Level vertices are already baked into world space, so a local pose
    /// matrix is conjugated by the instance transform: `T * M * T^-1`.
    /// Applying that to a baked vertex is equivalent to skinning the original
    /// mesh and then baking it, without changing the renderer's vertex layout.
    pub(crate) fn refresh_actor_animations(&mut self) {
        if let Some(duration) = self
            .level_parts
            .iter()
            .filter_map(|part| part.clip.as_ref().or(part.face_clip.as_ref()))
            .map(|clip| clip.duration_seconds)
            .reduce(f32::max)
        {
            self.duration = duration.max(0.1);
        }
        for part in &mut self.level_parts {
            if part.clip.is_some() {
                part.world_matrices = actor_world_matrices(part, self.time);
            }
        }
    }

    /// Conservative frustum test using the instance AABB in NDC.
    pub(crate) fn level_part_visible(&self, part: &super::LevelPart) -> bool {
        // Stage-driven state parts: show exactly the state the stage picked.
        if let Some(entity) = part.entity_id {
            let shown = self.stage_pieces.get(&entity).copied();
            match part.stage_state {
                Some(state) => {
                    if shown != Some(state) {
                        return false;
                    }
                }
                None => {
                    if let Some(state) = shown
                        && self.stage_available.contains(&(entity, state))
                    {
                        return false;
                    }
                }
            }
        }
        if !part.group.is_empty() && self.hidden_groups.contains(&part.group) {
            return false;
        }
        let category = part.detail.split(" | ").next().unwrap_or_default();
        if self
            .hidden_marker_categories
            .iter()
            .any(|hidden| hidden.eq_ignore_ascii_case(category))
        {
            return false;
        }
        let bounds = &part.bounds;
        let mut min = glam::Vec3::splat(f32::INFINITY);
        let mut max = glam::Vec3::splat(f32::NEG_INFINITY);
        for x in [bounds[0][0], bounds[1][0]] {
            for y in [bounds[0][1], bounds[1][1]] {
                for z in [bounds[0][2], bounds[1][2]] {
                    // Bounds are baked Z-up; the camera lives in Y-up.
                    let corner = glam::Vec3::new(x, -z, y);
                    min = min.min(corner);
                    max = max.max(corner);
                }
            }
        }
        if !min.is_finite() || !max.is_finite() {
            return true;
        }
        frustum_contains_aabb(&self.view_projection(), min, max)
    }

    /// The view-projection matrix of the current camera, built like the
    /// renderer's (`treovl-render::frame`).
    pub(crate) fn view_projection(&self) -> glam::Mat4 {
        let center = glam::Vec3::new(
            self.camera.target.x,
            self.camera.target.y,
            self.camera.target.z,
        );
        let eye = glam::Vec3::from_array(self.camera_eye());
        let view = treovl_render::look_at_rh(eye, center, glam::Vec3::Y);
        let aspect = self.width as f32 / self.height.max(1) as f32;
        let fov = self.camera.fov_degrees.to_radians().clamp(0.4, 2.0);
        let far = self.far_plane.clamp(100.0, 500_000.0);
        let near = (self.camera.distance * 0.01)
            .clamp(0.01, 10.0)
            .min(far * 0.1);
        treovl_render::perspective_rh_zo(fov, aspect, near, far) * view
    }

    /// Eye position and forward ray of one NDC point of the current camera.
    pub(crate) fn view_ray(&self, ndc: [f32; 2]) -> (glam::Vec3, glam::Vec3) {
        let eye = glam::Vec3::from_array(self.camera_eye());
        let center = glam::Vec3::new(
            self.camera.target.x,
            self.camera.target.y,
            self.camera.target.z,
        );
        let forward = (center - eye).normalize_or_zero();
        let right = forward.cross(glam::Vec3::Y).normalize_or_zero();
        let up = right.cross(forward);
        let aspect = self.width as f32 / self.height.max(1) as f32;
        let tan_half = (self.camera.fov_degrees.to_radians() * 0.5).tan();
        let direction = (forward + right * ndc[0] * aspect * tan_half + up * ndc[1] * tan_half)
            .normalize_or_zero();
        (eye, direction)
    }

    /// Nearest visible, non-blended level part under one NDC point.
    pub(crate) fn pick_level_part(&self, ndc: [f32; 2]) -> Option<usize> {
        let (eye, direction) = self.view_ray(ndc);
        let mut best: Option<(f32, usize)> = None;
        for (index, part) in self.level_parts.iter().enumerate() {
            if part.blend || !self.level_part_visible(part) {
                continue;
            }
            let category = part.detail.split(" | ").next().unwrap_or_default();
            // Terrain is a surface, not an object: it never takes the pick.
            if category.eq_ignore_ascii_case("Heightfield") {
                continue;
            }
            // Bounds are baked Z-up; the camera lives in Y-up.
            let mut min = glam::Vec3::splat(f32::INFINITY);
            let mut max = glam::Vec3::splat(f32::NEG_INFINITY);
            for x in [part.bounds[0][0], part.bounds[1][0]] {
                for y in [part.bounds[0][1], part.bounds[1][1]] {
                    for z in [part.bounds[0][2], part.bounds[1][2]] {
                        let corner = glam::Vec3::new(x, -z, y);
                        min = min.min(corner);
                        max = max.max(corner);
                    }
                }
            }
            let Some((entry, _)) = ray_aabb(eye, direction, min, max) else {
                continue;
            };
            let distance = entry.max(0.0);
            if best.is_none_or(|(best_distance, _)| distance < best_distance) {
                best = Some((distance, index));
            }
        }
        best.map(|(_, index)| index)
    }
}

/// Slab test of a ray against an axis-aligned box; returns the entry/exit
/// parameters when the ray hits it in front of or around the origin.
fn ray_aabb(
    origin: glam::Vec3,
    direction: glam::Vec3,
    min: glam::Vec3,
    max: glam::Vec3,
) -> Option<(f32, f32)> {
    let mut entry = f32::NEG_INFINITY;
    let mut exit = f32::INFINITY;
    for axis in 0..3 {
        let o = origin[axis];
        let d = direction[axis];
        if d.abs() < 1e-9 {
            if o < min[axis] || o > max[axis] {
                return None;
            }
            continue;
        }
        let inv = 1.0 / d;
        let mut t0 = (min[axis] - o) * inv;
        let mut t1 = (max[axis] - o) * inv;
        if t0 > t1 {
            std::mem::swap(&mut t0, &mut t1);
        }
        entry = entry.max(t0);
        exit = exit.min(t1);
        if entry > exit {
            return None;
        }
    }
    (exit >= 0.0).then_some((entry, exit))
}

/// Conservative frustum test of an axis-aligned box: false only when the
/// whole box lies outside one plane (Gribb/Hartmann extraction, WebGPU depth
/// range 0..1). Boxes behind the camera are rejected; boxes straddling a
/// plane are kept.
fn frustum_contains_aabb(view_proj: &glam::Mat4, min: glam::Vec3, max: glam::Vec3) -> bool {
    let row = |index: usize| view_proj.row(index);
    let (r0, r1, r2, r3) = (row(0), row(1), row(2), row(3));
    let planes = [
        r3 + r0, // left
        r3 - r0, // right
        r3 + r1, // bottom
        r3 - r1, // top
        r2,      // near (z >= 0)
        r3 - r2, // far
    ];
    for plane in planes {
        let positive = glam::Vec3::new(
            if plane.x >= 0.0 { max.x } else { min.x },
            if plane.y >= 0.0 { max.y } else { min.y },
            if plane.z >= 0.0 { max.z } else { min.z },
        );
        if plane.x * positive.x + plane.y * positive.y + plane.z * positive.z + plane.w < 0.0 {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::{frustum_contains_aabb, ray_aabb};

    #[test]
    fn frustum_keeps_boxes_in_front_and_drops_boxes_behind() {
        let proj = treovl_render::perspective_rh_zo(60f32.to_radians(), 1.0, 0.1, 1000.0);
        let view = treovl_render::look_at_rh(
            glam::Vec3::new(0.0, 0.0, 10.0),
            glam::Vec3::ZERO,
            glam::Vec3::Y,
        );
        let vp = proj * view;
        // A box at the origin lies in front of the camera.
        assert!(frustum_contains_aabb(
            &vp,
            glam::Vec3::splat(-1.0),
            glam::Vec3::splat(1.0)
        ));
        // A box behind the camera is rejected.
        assert!(!frustum_contains_aabb(
            &vp,
            glam::Vec3::new(-1.0, -1.0, 19.0),
            glam::Vec3::new(1.0, 1.0, 21.0)
        ));
        // A box far to the side is outside the 60 degree frustum.
        assert!(!frustum_contains_aabb(
            &vp,
            glam::Vec3::new(100.0, -1.0, -1.0),
            glam::Vec3::new(102.0, 1.0, 1.0)
        ));
    }

    #[test]
    fn ray_hits_and_misses_a_box() {
        let min = glam::Vec3::new(-1.0, -1.0, -1.0);
        let max = glam::Vec3::new(1.0, 1.0, 1.0);
        let hit = ray_aabb(glam::Vec3::new(0.0, 0.0, -5.0), glam::Vec3::Z, min, max);
        assert!(hit.is_some_and(|(entry, _)| (entry - 4.0).abs() < 1e-5));
        let miss = ray_aabb(glam::Vec3::new(0.0, 3.0, -5.0), glam::Vec3::Z, min, max);
        assert!(miss.is_none());
        // pointing away from the box
        let behind = ray_aabb(glam::Vec3::new(0.0, 0.0, -5.0), -glam::Vec3::Z, min, max);
        assert!(behind.is_none());
    }
}
