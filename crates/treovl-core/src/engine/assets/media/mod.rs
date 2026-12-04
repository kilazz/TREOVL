//! Media and resource assets: audio, face FX, materials, textures and VPK archives.

pub mod audio;
pub mod audio_decode;

// FaceFX modules live in `treovl-facefx`; re-exported to preserve paths.
pub use treovl_facefx::{
    face_rest, facefx, facefx_animation, facefx_archive, facefx_container, facefx_graph_eval,
    facefx_mapping, facefx_sdk, facefx_semantics, facefx_type_map,
};
pub mod bink2;
pub mod material;
pub mod texture;
pub mod video;
pub mod video_decode;
pub mod video_encode;
pub mod vpk;
