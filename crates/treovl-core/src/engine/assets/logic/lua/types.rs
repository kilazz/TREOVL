use serde::{Deserialize, Serialize};

pub const LUA_MAGIC: &[u8; 4] = b"\x1bLua";
pub const LUA_VERSION_50: u8 = 0x50;

#[derive(Debug, Serialize, Deserialize)]
pub struct LuaInfo {
    pub is_valid_50: bool,
    pub script_name: Option<String>,
    pub bytecode_len: usize,
    pub string_constants: Vec<String>,
}

pub const OP_NAMES: [&str; 35] = [
    "MOVE",
    "LOADK",
    "LOADBOOL",
    "LOADNIL",
    "GETUPVAL",
    "GETGLOBAL",
    "GETTABLE",
    "SETGLOBAL",
    "SETUPVAL",
    "SETTABLE",
    "NEWTABLE",
    "SELF",
    "ADD",
    "SUB",
    "MUL",
    "DIV",
    "POW",
    "UNM",
    "NOT",
    "CONCAT",
    "JMP",
    "EQ",
    "LT",
    "LE",
    "TEST",
    "CALL",
    "TAILCALL",
    "RETURN",
    "FORLOOP",
    "TFORLOOP",
    "TFORPREP",
    "SETLIST",
    "SETLISTO",
    "CLOSE",
    "CLOSURE",
];

#[derive(Debug, Clone)]
pub enum LuaConstant {
    Nil,
    Bool(bool),
    Number(f64),
    String(String),
}
