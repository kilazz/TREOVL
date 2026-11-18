//! The character actor: the JSON model, its configuration blocks, the equipment, the
//! AI and animation state, the sockets and the embedded payloads.

pub mod ai;
pub mod attachments;
pub mod config;
pub mod embedded;
pub mod equipment;
pub mod properties;
pub mod types;

pub use ai::*;
pub use attachments::*;
pub use config::*;
pub use embedded::*;
pub use equipment::*;
pub use properties::*;
pub use types::*;
