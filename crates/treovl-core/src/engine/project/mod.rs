//! Project level queries.
//!
//! Everything in here answers a question about the workspace on disk: which rigs does
//! it contain, which textures belong to a mesh, which animations fit it and how does
//! the composite mesh assemble. None of it touches the GUI, so it stays testable and
//! reusable from the CLI as well.

pub mod characters;
pub mod clips;
pub mod extract_check;
pub mod library;
pub mod lights;
pub mod mass_unpack;
pub mod mesh;
pub mod rigs;
pub mod scan;
pub mod textures;
pub mod types;

pub use characters::{CharacterIndex, CharacterInfo, CharacterMeshRef, build_character_index};
pub use clips::{
    build_static_facefx_animation_set, discover_body_animations, discover_companion_animations,
    discover_facefx_animations, facefx_curve_name_for_type,
};
pub use extract_check::{ExtractReport, verify_extract};
pub use library::{AssetBacking, AssetLibrary, LibraryAsset, LibraryKind};
pub use lights::{LightIndex, LightInfo, LightKind, build_light_index};
pub use mass_unpack::{MassUnpackSummary, mass_unpack};
pub use mesh::{
    alpha_mode_of, build_composite_mesh_assembly, load_mesh_with_smart_texture, mesh_bounds,
};
pub use rigs::{
    RigFit, describe_rig_fit, discover_all_project_rigs, find_master_skeleton,
    find_master_skeleton_for_mesh, rig_bind_bounds, rig_deviation, rig_fit,
};
pub use scan::{ScannedAsset, scan_project_assets, scan_workspace};
pub use textures::{
    resolve_library_textures, resolve_smart_texture_for_mesh, resolve_smart_textures_for_mesh,
};
pub use types::{AvailableRig, CachedAsset, RenderSubmesh, ResolvedTexture};

/// Normalizes an asset name so that two spellings of the same tag can be compared
/// (case, spaces, dashes and underscores are ignored).
#[inline]
pub fn normalize_asset_tag(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}
