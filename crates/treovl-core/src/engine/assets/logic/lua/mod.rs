//! Lua bytecode assets.

pub mod call_sites;
pub mod chunk;
pub mod decompiler;
pub mod disassembler;
pub mod helpers;
pub mod model;
pub mod types;

pub use call_sites::{CallArgument, CallSite, ArgKind, argument_text, call_sites, call_text};
pub use chunk::{extract_lua_bytecode, replace_lua_bytecode};
pub use decompiler::{decompile_lua_bytecode, decompile_lua_chunk};
pub use model::{LuaChunk, LuaFunction, LuaLocal, decode_instruction, parse_lua_chunk};
pub use disassembler::{disassemble_lua_bytecode, inspect_lua_bytecode};
pub use helpers::{
    compile_lua_script, find_luac_executable, find_luadec_executable, validate_lua_50_header,
};
pub use types::{LuaConstant, LuaInfo};
