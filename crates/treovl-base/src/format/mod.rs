//! Binary format layer of the Triumph Engine tooling.
//!
//! Everything in here describes the *container* level of the asset formats: the magic
//! signatures, the chunk identifiers, the byte order, the container tables, the length
//! prefixed strings and the checksums. The individual asset parsers live in
//! the higher-level crates.

pub mod chunk_id;
pub mod container;
pub mod crc;
pub mod endian;
pub mod list;
pub mod magic;
pub mod pack;
pub mod strings;

pub use chunk_id::*;
pub use container::*;
pub use crc::*;
pub use endian::*;
pub use list::*;
pub use magic::*;
pub use pack::*;
pub use strings::*;
