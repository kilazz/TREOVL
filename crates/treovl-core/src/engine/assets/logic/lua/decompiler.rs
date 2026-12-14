//! Rebuilds the source of a chunk from the byte code the game's compiler
//! produced.
//!
//! Ported from TowerHeart's `src/formats/script/src/decompile.cpp` (MIT; see
//! `docs/towerheart/`). The output is meant to compile back to the same bytes:
//! every token stands on the line of the instruction it was filed under, the
//! constants are met in the order of the constant table, and the shapes the
//! code generator of Lua 5.0 gives each construct are recognised one by one
//! rather than reconstructed from a general control-flow graph. An opcode the
//! scripts of the game never use is refused instead of guessed at, so the
//! result is either the source or an error, never plausible-looking noise.

use super::helpers::validate_lua_50_header;
use super::model::{Instruction, LuaChunk, LuaFunction, MAX_STACK, OpCode, decode_instruction};
use super::types::LuaConstant;
use anyhow::{Result, bail};
mod ast;
mod writer;
use self::ast::*;
use self::writer::*;

/// The last source line a statement may sit on.
const K_MAX_LINE: i32 = 100_000;

// Priorities of the operators, as the parser of Lua 5.0 has them: an operand
// needs parentheses when its own priority is below what its place demands.
const K_PRIORITY_OR: i32 = 1;
const K_PRIORITY_AND: i32 = 2;
const K_PRIORITY_COMPARE: i32 = 3;
const K_PRIORITY_CONCAT: i32 = 5; // right associative: left 5, right 4
const K_PRIORITY_ADD: i32 = 6;
const K_PRIORITY_MUL: i32 = 7;
const K_PRIORITY_UNARY: i32 = 8;
const K_PRIORITY_ATOM: i32 = 100;

const K_FIELDS_PER_FLUSH: u32 = 32; // SETLIST stores this many items per instruction

// ---------------------------------------------------------------------------
// text of the leaves
// ---------------------------------------------------------------------------

fn is_identifier(text: &str) -> bool {
    const RESERVED: [&str; 22] = [
        "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "if", "in",
        "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while", "",
    ];
    let bytes = text.as_bytes();
    let Some(&first) = bytes.first() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return false;
    }
    if !bytes
        .iter()
        .all(|&c| c.is_ascii_alphanumeric() || c == b'_')
    {
        return false;
    }
    !RESERVED[..21].contains(&text)
}

/// The shortest numeral the compiler of the game reads back to `value`:
/// integral values print as integers, fractions with the fewest digits that
/// survive the float rounding of that compiler (or a plain double when the
/// value is not a float, which six chunks of another tool contain).
fn source_number_text(value: f64) -> String {
    if value.floor() == value && value.abs() < 1e15 {
        return format!("{value:.0}");
    }
    let is_float = f64::from(value as f32) == value;
    for digits in 1..=17 {
        let text = format!("{value:.digits$}");
        if let Ok(back) = text.parse::<f64>() {
            let matches = if is_float {
                f64::from(back as f32) == value
            } else {
                back == value
            };
            if matches {
                return text;
            }
        }
    }
    format!("{value:.17}")
}

/// A string constant as Lua source: quotes, backslashes and control bytes
/// escaped, everything else kept as it came out of the chunk.
fn string_literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        let byte = c as u32;
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ if byte < 0x20 || byte == 0x7F => out.push_str(&format!("\\{byte:03}")),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

fn priority_of(e: &Expr) -> i32 {
    match e.kind {
        ExprKind::Or => K_PRIORITY_OR,
        ExprKind::And => K_PRIORITY_AND,
        ExprKind::Compare => K_PRIORITY_COMPARE,
        ExprKind::Concat => K_PRIORITY_CONCAT,
        ExprKind::Binary => {
            if e.text == "+" || e.text == "-" {
                K_PRIORITY_ADD
            } else {
                K_PRIORITY_MUL
            }
        }
        ExprKind::Unary | ExprKind::Not => K_PRIORITY_UNARY,
        _ => K_PRIORITY_ATOM,
    }
}

// ---------------------------------------------------------------------------
// text laid out on lines
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// the decompiler
// ---------------------------------------------------------------------------

/// A value an instruction left in a register and nothing has consumed yet.
#[derive(Debug, Clone)]
struct Pending {
    expr: Expr,
    valid: bool,
    call_base: i32, // register of the call this one is a further result of
}

impl Default for Pending {
    fn default() -> Self {
        Self {
            expr: Expr::make(ExprKind::Nil, ""),
            valid: false,
            call_base: -1,
        }
    }
}

/// One test of a condition: the comparison or TEST plus the jump behind it.
#[derive(Debug, Clone, Copy)]
struct Unit {
    start: i32,   // first instruction computing its operands
    test_pc: i32, // EQ, LT, LE or TEST; -1 for a bare jump
    jmp_pc: i32,
    target: i32,
}

struct Decompiler<'a> {
    f: &'a LuaFunction,
    code: Vec<Instruction>,
    local_reg: Vec<i32>,
    reg: Vec<Pending>,
    value_dest: i32, // register the last value logic was stored into
    w: Writer,
    depth: i32,
    child_text: Vec<String>,
    skip: usize,
}

mod imp;

fn is_test(op: OpCode) -> bool {
    matches!(op, OpCode::Eq | OpCode::Lt | OpCode::Le | OpCode::Test)
}

fn decompile_function(function: &LuaFunction) -> Result<String> {
    Decompiler::new(function)?.run()
}

fn decompile_closure_function(function: &LuaFunction) -> Result<String> {
    let body = Decompiler::new(function)?.run()?;
    let mut params = Vec::new();
    for i in 0..function.num_params as usize {
        if let Some(local) = function.locals.get(i) {
            params.push(local.name.clone());
        } else {
            params.push(format!("arg{}", i + 1));
        }
    }
    if function.is_vararg {
        params.push("...".to_string());
    }
    let body = body.trim();
    Ok(format!("function({}) {} end", params.join(", "), body))
}

pub fn decompile_lua_chunk(chunk: &LuaChunk) -> Result<String> {
    decompile_function(&chunk.main)
}

/// The source of the main chunk of `bytecode`, rebuilt so that the compiler of
/// the game gives the same bytes back.
pub fn decompile_lua_bytecode(bytecode: &[u8]) -> Result<String> {
    validate_lua_50_header(bytecode)?;
    let chunk = super::model::parse_lua_chunk(bytecode)?;
    decompile_lua_chunk(&chunk).map_err(|e| anyhow::anyhow!("cannot decompile: {e}"))
}
