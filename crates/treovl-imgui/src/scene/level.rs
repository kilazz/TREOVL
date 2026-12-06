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
        // Frame the whole level instead of leaving the camera at the origin
        // inside the terrain plane.
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for part in &parts {
            // Part bounds are in the raw Z-up space that the vertex shader
            // converts with (x, -z, y). The camera lives in Y-up, so convert
            // before framing.
            for corner in part.bounds {
                let world = [corner[0], -corner[2], corner[1]];
                for axis in 0..3 {
                    min[axis] = min[axis].min(world[axis]);
                    max[axis] = max[axis].max(world[axis]);
                }
            }
        }
        if min.iter().all(|v| v.is_finite()) && max.iter().all(|v| v.is_finite()) {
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
        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        for x in [bounds[0][0], bounds[1][0]] {
            for y in [bounds[0][1], bounds[1][1]] {
                for z in [bounds[0][2], bounds[1][2]] {
                    let ndc = self.world_to_ndc([x, y, z]);
                    if !ndc[0].is_finite() || !ndc[1].is_finite() {
                        continue;
                    }
                    for k in 0..2 {
                        min[k] = min[k].min(ndc[k]);
                        max[k] = max[k].max(ndc[k]);
                    }
                }
            }
        }
        // Reject only when the whole AABB is outside one frustum plane.
        !(max[0] < -1.0 || min[0] > 1.0 || max[1] < -1.0 || min[1] > 1.0)
    }
}
