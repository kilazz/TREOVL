//! Magic signatures of the Triumph Engine asset formats.

pub const TEX_3D: &[u8; 4] = b"\x3D\x00\x41\x00";
pub const TEX_CUBEMAP: &[u8; 4] = b"\x99\x00\x41\x00";
pub const TEX_INTERFACE: &[u8; 4] = b"\x98\x00\x41\x00";
pub const TEX_MIPMAP: &[u8; 4] = b"\x24\x00\x41\x00";
pub const AUDIO_WAV: &[u8; 4] = b"\x00\x00\xA1\x00";
pub const MESH: &[u8; 4] = b"\x35\x00\x41\x00";
pub const ANIM_CLIP: &[u8; 4] = b"\x05\x00\x41\x00";
pub const ANIM_TRACK: &[u8; 4] = b"\x07\x00\x41\x00";
pub const OBJECT: &[u8; 4] = b"\x4B\x00\x41\x00";
pub const LUA: &[u8; 4] = b"\x1bLua";
pub const EVENT: &[u8; 4] = b"\xB0\x00\x00\x04";
pub const CONTAINER_MAGIC: &[u8; 3] = b"\x01\x01\x00";
