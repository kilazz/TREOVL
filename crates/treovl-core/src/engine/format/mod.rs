//! Binary format layer — provided by `treovl-base` so that `treovl-facefx`
//! can use it without depending on the full core pipeline. Every existing
//! `crate::engine::format::*` path keeps working via this re-export.

pub use treovl_base::format::*;
