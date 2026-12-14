use super::parse_face_clip;
use treovl_core::engine::assets::animation::AnimationClip;

#[test]
fn level_actor_matrices_follow_clip_time_and_conjugation() {
    use treovl_core::engine::assets::animation::{
        AnimationClip, BoneTrack, KeyframeRotation, ObjectBone,
    };
    use treovl_core::engine::math::{BoneRotation, Vector3, Vector4};
    use treovl_core::engine::project::types::RenderSubmesh;

    let bone = ObjectBone {
        name: "Root".into(),
        matrix: glam::Mat4::IDENTITY.to_cols_array(),
        rotation: Vector4 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
        },
        translation: Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        bone_id: 0,
        parent_index: -1,
        next_sibling_index: -1,
        first_child_index: -1,
        aux_id: 0,
    };
    let mesh = RenderSubmesh {
        name: "test".into(),
        rest_positions: Vec::new(),
        rest_normals: Vec::new(),
        rest_tangents: Vec::new(),
        joints: vec![[0; 4]],
        weights: vec![Vector4 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
            w: 0.0,
        }],
        bones: vec![bone],
        indices: Vec::new(),
        uvs: Vec::new(),
        texture: None,
        normal_texture: None,
        mask_texture: None,
        has_skin_data: true,
        is_terrain: false,
        stride: 53,
        attribute_names: Vec::new(),
        palette_names: Vec::new(),
        aux_block_ids: Vec::new(),
        auxiliary_matrix_count: 0,
        deform_centers: Vec::new(),
        colors: Vec::new(),
        alpha_mode: Default::default(),
    };
    let mut part = super::LevelPart::new("test".into(), mesh, [[0.0; 3]; 2], 0);
    part.clip = Some(AnimationClip {
        name: "idle".into(),
        target_rig: String::new(),
        frame_rate: 30.0,
        duration_seconds: 2.0,
        bone_tracks: vec![BoneTrack {
            bone_name: "Root".into(),
            translations: Vec::new(),
            rotations: vec![
                KeyframeRotation {
                    time_seconds: 0.0,
                    rotation_euler: BoneRotation::default(),
                    rotation_quat: Vector4 {
                        x: 0.0,
                        y: 0.0,
                        z: 0.0,
                        w: 1.0,
                    },
                },
                KeyframeRotation {
                    time_seconds: 1.0,
                    rotation_euler: BoneRotation::default(),
                    rotation_quat: {
                        let q = glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
                        Vector4 {
                            x: q.x,
                            y: q.y,
                            z: q.z,
                            w: q.w,
                        }
                    },
                },
            ],
            offset_to_rest: false,
        }],
        offsets_to_rest_pose: false,
    });
    part.instance = glam::Mat4::from_translation(glam::Vec3::new(10.0, 0.0, 0.0));

    let start = super::actor_world_matrices(&part, 0.0);
    let later = super::actor_world_matrices(&part, 1.0);
    assert_eq!(start.len(), 1);
    assert!(
        start[0].to_cols_array() != later[0].to_cols_array(),
        "clip time did not change the pose"
    );
    // Conjugation cancels the instance translation for an identity pose:
    // the baked vertex already carries it.
    let identity = glam::Mat4::IDENTITY.to_cols_array();
    assert!(
        start[0]
            .to_cols_array()
            .iter()
            .zip(&identity)
            .all(|(a, b)| (a - b).abs() < 1e-3),
        "bind pose should not move baked vertices"
    );
}

#[test]
fn facefx_json_is_deserialized_directly() {
    let clip = AnimationClip {
        name: "d1_main@20".into(),
        target_rig: "Minion".into(),
        frame_rate: 30.0,
        duration_seconds: 1.5,
        bone_tracks: Vec::new(),
        offsets_to_rest_pose: true,
    };
    let json = serde_json::to_vec(&clip).unwrap();
    let parsed = parse_face_clip(&json, true).unwrap();
    assert_eq!(parsed.name, clip.name);
    assert!((parsed.duration_seconds - 1.5).abs() < 1e-6);
    assert!(parsed.offsets_to_rest_pose);
}

#[cfg(test)]
mod bounds_tests {
    use super::super::LevelPart;
    use treovl_core::engine::project::types::RenderSubmesh;

    fn empty_mesh() -> RenderSubmesh {
        RenderSubmesh {
            name: "test".into(),
            rest_positions: Vec::new(),
            rest_normals: Vec::new(),
            rest_tangents: Vec::new(),
            joints: Vec::new(),
            weights: Vec::new(),
            bones: Vec::new(),
            indices: Vec::new(),
            uvs: Vec::new(),
            texture: None,
            normal_texture: None,
            mask_texture: None,
            colors: Vec::new(),
            alpha_mode: Default::default(),
            has_skin_data: false,
            is_terrain: false,
            stride: 32,
            attribute_names: Vec::new(),
            palette_names: Vec::new(),
            aux_block_ids: Vec::new(),
            auxiliary_matrix_count: 0,
            deform_centers: Vec::new(),
        }
    }

    #[test]
    fn edit_transform_derives_bounds_in_final_space() {
        // Baked Z-up box: x 0..1, y 0..2, z 0..4. The shader shows it as
        // (x, -z, y), so its Y extent on screen is -4..0.
        let mut part = LevelPart::new(
            "test".into(),
            empty_mesh(),
            [[0.0, 0.0, 0.0], [1.0, 2.0, 4.0]],
            0,
        );
        assert_eq!(part.bounds, [[0.0, 0.0, 0.0], [1.0, 2.0, 4.0]]);
        part.translate([0.0, 5.0, 0.0]);
        // The box is stored in baked Z-up space. On screen it now spans
        // x 0..1, y 1..5, z 0..2, and the inverse of (x, -z, y) is (x, z, -y):
        // baked Y keeps the screen Z (0..2) and baked Z is the negated screen
        // Y (-5..-1).
        let [min, max] = part.bounds;
        assert!((min[2] + 5.0).abs() < 1e-5, "{:?}", part.bounds);
        assert!((max[2] + 1.0).abs() < 1e-5, "{:?}", part.bounds);
        assert!((min[1] - 0.0).abs() < 1e-5, "{:?}", part.bounds);
        assert!((max[1] - 2.0).abs() < 1e-5, "{:?}", part.bounds);
        assert!((min[0] - 0.0).abs() < 1e-5, "{:?}", part.bounds);
        assert!((max[0] - 1.0).abs() < 1e-5, "{:?}", part.bounds);
        assert!((part.position[1] - 5.0).abs() < 1e-5);
        // Round trip: the stored bounds converted back to world space must
        // still cover the placed box, or frustum culling rejects it.
        let a = treovl_core::engine::math::dx9_to_world(glam::Vec3::from_array(min));
        let b = treovl_core::engine::math::dx9_to_world(glam::Vec3::from_array(max));
        let world_min = a.min(b);
        let world_max = a.max(b);
        assert!(world_min.x <= 0.0 && world_min.y <= 1.0 && world_min.z <= 0.0);
        assert!(world_max.x >= 1.0 && world_max.y >= 5.0 && world_max.z >= 2.0);
    }
}
