//! Binary format layer of the Triumph Engine tooling.
//!
//! Everything in here describes the *container* level of the asset formats: the magic
//! signatures, the chunk identifiers, the byte order, the container tables, the length
//! prefixed strings and the checksums. The individual asset parsers live in
//! [`crate::engine::assets`].

pub mod chunk_id;
pub mod container;
pub mod crc;
pub mod endian;
pub mod magic;
pub mod strings;

pub use chunk_id::*;
pub use container::*;
pub use crc::*;
pub use endian::*;
pub use magic::*;
pub use strings::*;
