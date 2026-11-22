pub mod bone;
pub mod clip;
pub mod diagnostics;
pub mod gltf_export;
pub mod gltf_import;
pub mod import;
pub mod kinematics;
pub mod rig;

// Unified re-exports to maintain 100% backward compatibility across the codebase
pub use bone::{ObjectBone, RawObjectBone, parse_facefx_master_bones, parse_object_bone_container};
pub use clip::{
    AnimationClip, BoneTrack, KeyframeRotation, KeyframeTranslation, parse_animation_clip,
};
pub use diagnostics::{SkeletonDiagnostics, run_deep_skeleton_diagnostics};
pub use gltf_export::{
    export_animation_to_glb, export_animation_to_json, export_skeleton_to_glb, gltf_basis_quat,
};
pub use gltf_import::import_animation_from_glb;
pub use import::import_animation_from_json;
pub use kinematics::{
    SkinningOutput, compute_skinning_matrices, compute_skinning_matrices_for_rig, sample_rotation,
    sample_translation,
};
pub use rig::{
    BindPose, BindPoseSource, RigMapping, build_bind_pose, build_hierarchy_globals,
    map_rigs_by_name, normalize_bone_name,
};
