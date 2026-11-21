//! TREOVL's static FaceFX SDK — runtime, compiler, editor, writer and lip sync.
//!
//! Reverse-engineered from FaceFXDLL.dll and `Overlord2.exe.unpacked.exe`.
//! Depends only on [`treovl_base`] (math, format primitives, animation data
//! model) — no native DLL and no dependency on the full TREOVL core pipeline.

pub mod face_rest;
pub mod facefx;
pub mod facefx_animation;
pub mod facefx_archive;
pub mod facefx_container;
pub mod facefx_graph_eval;
pub mod facefx_mapping;
pub mod facefx_sdk;
pub mod facefx_semantics;
pub mod facefx_type_map;
pub mod util;

/// Re-exports of the SDK submodules under a shorter path.
pub use facefx_sdk::*;
