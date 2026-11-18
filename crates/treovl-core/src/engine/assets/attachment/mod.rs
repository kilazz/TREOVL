//! Item / weapon attachment assets.

pub mod export;
pub mod import;
pub mod transform;
pub mod triggers;
pub mod types;

pub use crate::engine::assets::socket::ItemSocketConfigJson;
pub use export::export_attachment_to_json;
pub use import::{import_attachment_from_json, import_attachment_from_json_with_endian};
pub use transform::{build_transform_offset, parse_transform_offset};
pub use triggers::{parse_item_trigger_actions, rebuild_item_trigger_actions};
pub use types::*;
