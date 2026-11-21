//! A self-contained FaceFX SDK clone in Rust.
//!
//! Reconstructed from FaceFXDLL.dll (runtime + format) and
//! Overlord2.exe.unpacked.exe (editor-side `FxCompiledFaceGraph::Compile`,
//! `FUN_00A5B800`). No native DLL is needed.
//!
//! - [`editable`] — editable `FxFaceGraph` + `Compile`/`Decompile` port + property
//!   editor (JSON roundtrip).
//! - [`runtime`] — `FxActorInstance`-style playback, animation state machine,
//!   transitions and crossfade blending.
//! - [`objects`] — generic tagged `FxObject` serialization.
//! - [`lipsync`] — phoneme-event → viseme-curve lip sync.

pub mod editable;
pub mod lipsync;
pub mod objects;
pub mod runtime;
