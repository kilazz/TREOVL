//! The character actor: the JSON model, its configuration blocks, the equipment, the
//! AI and animation state, the sockets and the embedded payloads.

pub mod actor;
pub mod breakable;
pub mod export;
pub mod import;

pub use actor::*;
pub use breakable::*;
pub use export::{ExtractedCharacter, export_character, export_character_to_json};
pub use import::{
    import_character_from_json, import_character_from_json_files,
    import_character_from_json_with_externals, import_character_from_json_with_external_blobs,
};
