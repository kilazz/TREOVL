//! Map placement helpers ported from TowerHeart
//! (`src/formats/map/placement.hpp/.cpp`): scale sampling, terrain ground
//! height, instance matrix construction, entity classification and
//! helper-model recognition. Kept as pure functions on primitive TREOVL
//! types so they do not depend on TowerHeart's ObjectTemplate/TemplateIndex
//! abstractions.

/// Minimal terrain height grid (one cell = one unit on both axes).
#[derive(Debug, Clone, Default)]
pub struct TerrainGrid {
    pub width: usize,
    pub height: usize,
    pub heights: Vec<f32>,
}

impl TerrainGrid {
    pub fn usable(&self) -> bool {
        self.width > 0 && self.height > 0 && self.heights.len() >= self.width * self.height
    }
}

/// Scale one entity is placed at: `min + (max - min) * seed / 255` when a
/// seed byte is present; otherwise the plain size clamped into `[min, max]`.
///
/// A template whose stored range is not a real range (missing fields read as
/// zero, garbage bytes as denormals) places the entity at scale 1, exactly as
/// TowerHeart's `instanceScale` does.
pub fn instance_scale(min: f32, max: f32, seed: Option<u8>, size: f32) -> f32 {
    if !(min.is_finite() && max.is_finite() && max > min) {
        return 1.0;
    }
    match seed {
        Some(s) => min + (max - min) * (s as f32 / 255.0),
        None => size.clamp(min, max),
    }
}

/// Height of the ground under (x, z): bilinear blend of the four cells
/// around it. Off-grid points take the nearest edge; a unusable grid
/// answers 0.
pub fn ground_height(terrain: &TerrainGrid, x: f32, z: f32) -> f32 {
    if !terrain.usable() {
        return 0.0;
    }
    let w = terrain.width as f32;
    let h = terrain.height as f32;
    let cx = x.clamp(0.0, w - 1.0);
    let cz = z.clamp(0.0, h - 1.0);
    let x0 = cx.floor() as usize;
    let z0 = cz.floor() as usize;
    let x1 = (x0 + 1).min(terrain.width - 1);
    let z1 = (z0 + 1).min(terrain.height - 1);
    let fx = cx - x0 as f32;
    let fz = cz - z0 as f32;
    let h00 = terrain.heights[z0 * terrain.width + x0];
    let h10 = terrain.heights[z0 * terrain.width + x1];
    let h01 = terrain.heights[z1 * terrain.width + x0];
    let h11 = terrain.heights[z1 * terrain.width + x1];
    let h0 = h00 * (1.0 - fx) + h10 * fx;
    let h1 = h01 * (1.0 - fx) + h11 * fx;
    h0 * (1.0 - fz) + h1 * fz
}

/// Instance matrix of one entity: T * R * S in row-vector form (translation
/// in the last row). Quaternion is read as a row-vector rotation.
pub fn instance_matrix(position: [f32; 3], rotation: [f32; 4], scale: f32) -> [[f32; 4]; 4] {
    let (qx, qy, qz, qw) = (rotation[0], rotation[1], rotation[2], rotation[3]);
    let r00 = 1.0 - 2.0 * (qy * qy + qz * qz);
    let r01 = 2.0 * (qx * qy + qz * qw);
    let r02 = 2.0 * (qx * qz - qy * qw);
    let r10 = 2.0 * (qx * qy - qz * qw);
    let r11 = 1.0 - 2.0 * (qx * qx + qz * qz);
    let r12 = 2.0 * (qy * qz + qx * qw);
    let r20 = 2.0 * (qx * qz + qy * qw);
    let r21 = 2.0 * (qy * qz - qx * qw);
    let r22 = 1.0 - 2.0 * (qx * qx + qy * qy);
    [
        [r00 * scale, r01 * scale, r02 * scale, 0.0],
        [r10 * scale, r11 * scale, r12 * scale, 0.0],
        [r20 * scale, r21 * scale, r22 * scale, 0.0],
        [position[0], position[1], position[2], 1.0],
    ]
}

/// What one entity of a map becomes in a scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityPlacement {
    Model,
    Marker,
    Skipped,
}

/// Sorts one entity into Model/Marker/Skipped. An entity without a position
/// is skipped; `template_found` says a template resolves; `model_found` says
/// a pack holds the record the template names.
pub fn placement_of(
    has_position: bool,
    template_found: bool,
    model_found: bool,
) -> EntityPlacement {
    if !has_position {
        return EntityPlacement::Skipped;
    }
    if template_found && model_found {
        EntityPlacement::Model
    } else if template_found {
        EntityPlacement::Marker
    } else {
        EntityPlacement::Skipped
    }
}

/// Is `model_chunk` one of the stand-in models the map editor draws for
/// entities without a shape of their own? Recognised by the namespace tokens
/// the game's packs use (MAPEDITOR / WNBLOCKERS).
pub fn is_editor_helper_model(model_chunk: &str) -> bool {
    let u = model_chunk.to_ascii_uppercase();
    u.contains("MAPEDITOR") || u.contains("WNBLOCKERS")
}

/// Stand-in model name the editor draws for a helper model. Returns `None`
/// when `model_chunk` is not a helper.
pub fn stand_in_model(model_chunk: &str) -> Option<&'static str> {
    if !is_editor_helper_model(model_chunk) {
        return None;
    }
    let u = model_chunk.to_ascii_uppercase();
    if u.contains("POINT") || u.contains("LIGHT") {
        Some("MAPEDITOR/point_light")
    } else {
        Some("MAPEDITOR/box")
    }
}

/// Model that should actually be drawn for an entity: the stand-in for helper
/// models, otherwise the entity's own model name.
pub fn drawn_model(model_chunk: &str) -> &str {
    stand_in_model(model_chunk).unwrap_or(model_chunk)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_scale_with_seed() {
        let s = instance_scale(1.0, 3.0, Some(127), 2.0);
        assert!((s - (1.0 + 2.0 * 127.0 / 255.0)).abs() < 1e-5);
    }

    #[test]
    fn instance_scale_without_seed_clamps() {
        assert_eq!(instance_scale(1.0, 3.0, None, 5.0), 3.0);
        assert_eq!(instance_scale(1.0, 3.0, None, 0.5), 1.0);
    }

    #[test]
    fn instance_scale_rejects_a_broken_range() {
        // garbage template fields used to reach f32::clamp and panic
        assert_eq!(instance_scale(3.6e-43, 0.0, None, 1.0), 1.0);
        assert_eq!(instance_scale(f32::NAN, 0.0, None, 1.0), 1.0);
        assert_eq!(instance_scale(2.0, 2.0, Some(10), 1.0), 1.0);
    }

    #[test]
    fn ground_height_flat() {
        let t = TerrainGrid {
            width: 2,
            height: 2,
            heights: vec![5.0; 4],
        };
        assert!((ground_height(&t, 0.5, 0.5) - 5.0).abs() < 1e-6);
    }

    #[test]
    fn ground_height_bilinear() {
        let t = TerrainGrid {
            width: 2,
            height: 2,
            heights: vec![0.0, 0.0, 0.0, 4.0],
        };
        assert!((ground_height(&t, 1.0, 1.0) - 4.0).abs() < 1e-6);
    }

    #[test]
    fn ground_height_unusable() {
        let t = TerrainGrid::default();
        assert_eq!(ground_height(&t, 1.0, 1.0), 0.0);
    }

    #[test]
    fn instance_matrix_identity_rotation() {
        let m = instance_matrix([1.0, 2.0, 3.0], [0.0, 0.0, 0.0, 1.0], 1.0);
        assert_eq!(m[3], [1.0, 2.0, 3.0, 1.0]);
        assert!((m[0][0] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn placement_classifies() {
        assert_eq!(placement_of(false, true, true), EntityPlacement::Skipped);
        assert_eq!(placement_of(true, true, true), EntityPlacement::Model);
        assert_eq!(placement_of(true, true, false), EntityPlacement::Marker);
        assert_eq!(placement_of(true, false, false), EntityPlacement::Skipped);
    }

    #[test]
    fn editor_helper_detection() {
        assert!(is_editor_helper_model("MAPEDITOR/point_light"));
        assert!(is_editor_helper_model("wnblockers/box"));
        assert!(!is_editor_helper_model("PROPS/chest"));
    }

    #[test]
    fn drawn_and_stand_in() {
        assert_eq!(drawn_model("PROPS/chest"), "PROPS/chest");
        assert_eq!(stand_in_model("PROPS/chest"), None);
        assert!(stand_in_model("MAPEDITOR/point_light").is_some());
        assert_ne!(drawn_model("WNBLOCKERS/box"), "WNBLOCKERS/box");
    }
}
