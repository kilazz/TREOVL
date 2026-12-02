//! The typed Lua 5.0 chunk: header, the tree of function prototypes with their
//! line information, constants, locals and code.
//!
//! Ported from TowerHeart's `src/formats/script/include/th/script/lua50.hpp`
//! and `src/formats/script/src/lua50.cpp` (MIT; the same attribution as
//! `docs/towerheart/`). Only the layout the game ships is accepted: little
//! endian, 4-byte int / size_t / Instruction, 8-byte number.
//!
//! Strings are kept byte for byte: every byte becomes the character of the
//! same code, which the game's Windows-1252 source encoding turns back into
//! that byte.

use super::types::{LUA_MAGIC, LUA_VERSION_50, OP_NAMES};
use anyhow::{Result, bail};
use byteorder::{LittleEndian, ReadBytesExt};
use std::io::Cursor;

/// The number Lua 5.0 writes after the header to prove the number format.
pub const LUA_TEST_NUMBER: f64 = 3.141_592_653_589_793_3e7;

/// The twelve bytes in front of every chunk plus the test number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LuaHeader {
    pub endianness: u8, // 1 = little
    pub size_of_int: u8,
    pub size_of_size_t: u8,
    pub size_of_instruction: u8,
    pub size_op: u8, // instruction field widths, in bits
    pub size_a: u8,
    pub size_b: u8,
    pub size_c: u8,
    pub size_of_number: u8,
    pub test_number: f64,
}

impl LuaHeader {
    fn read(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < 18 {
            bail!("Lua header is shorter than 18 bytes");
        }
        let test_number = f64::from_le_bytes(bytes[10..18].try_into().unwrap_or_default());
        let header = Self {
            endianness: bytes[1],
            size_of_int: bytes[2],
            size_of_size_t: bytes[3],
            size_of_instruction: bytes[4],
            size_op: bytes[5],
            size_a: bytes[6],
            size_b: bytes[7],
            size_c: bytes[8],
            size_of_number: bytes[9],
            test_number,
        };
        if header.endianness != 1 {
            bail!("Lua chunk is not little endian");
        }
        if (
            header.size_of_int,
            header.size_of_size_t,
            header.size_of_instruction,
        ) != (4, 4, 4)
            || (header.size_op, header.size_a, header.size_b, header.size_c) != (6, 8, 9, 9)
            || header.size_of_number != 8
        {
            bail!("Lua chunk uses an instruction layout the game does not ship");
        }
        if header.test_number != LUA_TEST_NUMBER {
            bail!("Lua chunk carries no test number");
        }
        Ok(header)
    }
}

/// A local variable and the instruction range it is alive over.
#[derive(Debug, Clone, PartialEq)]
pub struct LuaLocal {
    pub name: String,
    pub start_pc: i32,
    pub end_pc: i32,
}

/// One prototype: the main chunk or a function nested in it.
#[derive(Debug, Clone, Default)]
pub struct LuaFunction {
    /// Chunk name. A nested function stores nothing when it shares the name
    /// of its parent, in which case the parent's name is copied in here.
    pub source: String,
    pub line_defined: i32,
    pub num_upvalues: u8,
    pub num_params: u8,
    pub is_vararg: bool,
    pub max_stack: u8,
    /// One source line per instruction.
    pub line_info: Vec<i32>,
    pub locals: Vec<LuaLocal>,
    pub upvalues: Vec<String>,
    pub constants: Vec<super::types::LuaConstant>,
    pub children: Vec<LuaFunction>,
    pub code: Vec<u32>,
}

#[derive(Debug, Clone)]
pub struct LuaChunk {
    pub header: LuaHeader,
    pub main: LuaFunction,
    /// Bytes the chunk takes; a record may hold slack behind it.
    pub size: usize,
}

/// The opcodes of Lua 5.0 in their own numbering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpCode {
    Move = 0,
    LoadK,
    LoadBool,
    LoadNil,
    GetUpval,
    GetGlobal,
    GetTable,
    SetGlobal,
    SetUpval,
    SetTable,
    NewTable,
    Self_,
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Unm,
    Not,
    Concat,
    Jmp,
    Eq,
    Lt,
    Le,
    Test,
    Call,
    TailCall,
    Return,
    ForLoop,
    TForLoop,
    TForPrep,
    SetList,
    SetListO,
    Close,
    Closure,
}

/// Opcodes Lua 5.0 has, `MOVE` .. `CLOSURE`.
pub const OP_CODE_COUNT: u8 = 35;

/// An RK operand below this is a register, from it on it indexes the
/// constants: Lua 5.0 splits at `MAXSTACK`, 250 (5.1 moved the split to 256).
pub const MAX_STACK: u16 = 250;

/// Bias of the signed sBx field: `(2^18 - 1) / 2`.
pub const MAX_ARG_SBX: i32 = 131071;

/// One instruction word split into its fields. Lua 5.0 packs them from the
/// low bit up as OP (6 bits), C (9), B (9), A (8); Bx is C and B read as one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Instruction {
    pub opcode: u8,
    pub a: u8,
    pub b: u16,
    pub c: u16,
    pub bx: u32,
    pub sbx: i32,
}

impl Instruction {
    /// False when the six opcode bits name no opcode of Lua 5.0.
    pub fn known(&self) -> bool {
        self.opcode < OP_CODE_COUNT
    }

    pub fn op(&self) -> OpCode {
        match self.opcode {
            0 => OpCode::Move,
            1 => OpCode::LoadK,
            2 => OpCode::LoadBool,
            3 => OpCode::LoadNil,
            4 => OpCode::GetUpval,
            5 => OpCode::GetGlobal,
            6 => OpCode::GetTable,
            7 => OpCode::SetGlobal,
            8 => OpCode::SetUpval,
            9 => OpCode::SetTable,
            10 => OpCode::NewTable,
            11 => OpCode::Self_,
            12 => OpCode::Add,
            13 => OpCode::Sub,
            14 => OpCode::Mul,
            15 => OpCode::Div,
            16 => OpCode::Pow,
            17 => OpCode::Unm,
            18 => OpCode::Not,
            19 => OpCode::Concat,
            20 => OpCode::Jmp,
            21 => OpCode::Eq,
            22 => OpCode::Lt,
            23 => OpCode::Le,
            24 => OpCode::Test,
            25 => OpCode::Call,
            26 => OpCode::TailCall,
            27 => OpCode::Return,
            28 => OpCode::ForLoop,
            29 => OpCode::TForLoop,
            30 => OpCode::TForPrep,
            31 => OpCode::SetList,
            32 => OpCode::SetListO,
            33 => OpCode::Close,
            _ => OpCode::Closure,
        }
    }

    /// `"GETGLOBAL"`, `"UNKNOWN"` when the opcode is none of Lua 5.0.
    pub fn name(&self) -> &'static str {
        OP_NAMES
            .get(self.opcode as usize)
            .copied()
            .unwrap_or("UNKNOWN")
    }
}

/// The instructions a CLOSURE is followed by that name the upvalues of the
/// function it makes; none for every other opcode.
pub fn closure_upvalues(function: &LuaFunction, instruction: &Instruction) -> usize {
    if !instruction.known() || instruction.op() != OpCode::Closure {
        return 0;
    }
    function
        .children
        .get(instruction.bx as usize)
        .map_or(0, |child| child.num_upvalues as usize)
}

pub fn decode_instruction(word: u32) -> Instruction {
    let bx = (word >> 6) & 0x3FFFF;
    Instruction {
        opcode: (word & 0x3F) as u8,
        a: ((word >> 24) & 0xFF) as u8,
        b: ((word >> 15) & 0x1FF) as u16,
        c: ((word >> 6) & 0x1FF) as u16,
        bx,
        sbx: bx as i32 - MAX_ARG_SBX,
    }
}

/// A string as the chunk stores it: the counted bytes without their closing
/// NUL, decoded one byte per character.
fn read_string(cur: &mut Cursor<&[u8]>) -> Result<String> {
    let len = cur.read_u32::<LittleEndian>()? as usize;
    if len > 1 << 20 {
        bail!("Lua string of {len} bytes exceeds the limit");
    }
    let pos = cur.position() as usize;
    let data = cur.get_ref();
    let end = pos
        .checked_add(len)
        .filter(|end| *end <= data.len())
        .ok_or_else(|| anyhow::anyhow!("unexpected end of chunk inside a string"))?;
    let raw = &data[pos..end];
    cur.set_position(end as u64);
    let raw = raw.strip_suffix(&[0]).unwrap_or(raw);
    Ok(raw.iter().map(|&b| b as char).collect())
}

fn read_count(cur: &mut Cursor<&[u8]>, what: &str, limit: usize) -> Result<usize> {
    let remaining = cur.get_ref().len().saturating_sub(cur.position() as usize);
    let count = cur.read_u32::<LittleEndian>()? as usize;
    if count > remaining || count > limit {
        bail!("corrupted {what} count: {count}");
    }
    Ok(count)
}

fn parse_function(
    cur: &mut Cursor<&[u8]>,
    parent_source: &str,
    depth: usize,
) -> Result<LuaFunction> {
    if depth > 64 {
        bail!("nested prototypes deeper than 64 levels");
    }
    let stored_source = read_string(cur)?;
    let source = if stored_source.is_empty() {
        parent_source.to_string()
    } else {
        stored_source
    };
    let line_defined = cur.read_u32::<LittleEndian>()? as i32;
    let num_upvalues = cur.read_u8()?;
    let num_params = cur.read_u8()?;
    let is_vararg = cur.read_u8()? != 0;
    let max_stack = cur.read_u8()?;

    let num_lines = read_count(cur, "line info", 1 << 20)?;
    let mut line_info = Vec::with_capacity(num_lines.min(4096));
    for _ in 0..num_lines {
        line_info.push(cur.read_u32::<LittleEndian>()? as i32);
    }

    let num_locals = read_count(cur, "local variables", 65_536)?;
    let mut locals = Vec::with_capacity(num_locals.min(1024));
    for _ in 0..num_locals {
        locals.push(LuaLocal {
            name: read_string(cur)?,
            start_pc: cur.read_u32::<LittleEndian>()? as i32,
            end_pc: cur.read_u32::<LittleEndian>()? as i32,
        });
    }

    let num_upvalues_names = read_count(cur, "upvalues", 256)?;
    let mut upvalues = Vec::with_capacity(num_upvalues_names);
    for _ in 0..num_upvalues_names {
        upvalues.push(read_string(cur)?);
    }

    let num_constants = read_count(cur, "constants", 65_536)?;
    let mut constants = Vec::with_capacity(num_constants.min(1024));
    for _ in 0..num_constants {
        let tag = cur.read_u8()?;
        constants.push(match tag {
            0 => super::types::LuaConstant::Nil,
            1 => super::types::LuaConstant::Bool(cur.read_u8()? != 0),
            3 => super::types::LuaConstant::Number(cur.read_f64::<LittleEndian>()?),
            4 => super::types::LuaConstant::String(read_string(cur)?),
            _ => bail!("unknown constant tag: {tag}"),
        });
    }

    let num_children = read_count(cur, "nested prototypes", 1024)?;
    let mut children = Vec::with_capacity(num_children);
    for _ in 0..num_children {
        children.push(parse_function(cur, &source, depth + 1)?);
    }

    let num_code = read_count(cur, "bytecode instructions", 1 << 20)?;
    let mut code = Vec::with_capacity(num_code.min(4096));
    for _ in 0..num_code {
        code.push(cur.read_u32::<LittleEndian>()?);
    }

    Ok(LuaFunction {
        source,
        line_defined,
        num_upvalues,
        num_params,
        is_vararg,
        max_stack,
        line_info,
        locals,
        upvalues,
        constants,
        children,
        code,
    })
}

/// Reads the header and the whole function tree.
pub fn parse_lua_chunk(data: &[u8]) -> Result<LuaChunk> {
    if data.len() < 22 || &data[..4] != LUA_MAGIC {
        bail!("missing Lua signature");
    }
    if data[4] != LUA_VERSION_50 {
        bail!(
            "incompatible Lua version (0x{:02X}); the game uses 0x50",
            data[4]
        );
    }
    let header = LuaHeader::read(&data[4..22])?;
    let mut cur = Cursor::new(&data[22..]);
    let main = parse_function(&mut cur, "", 0)?;
    Ok(LuaChunk {
        header,
        main,
        size: 22 + cur.position() as usize,
    })
}
