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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExprKind {
    Nil,
    True,
    False,
    Number,
    String,
    Global,
    Local,
    Index,
    Call,
    Method,  // `table:name` before a call
    Binary,  // + - * /
    Compare, // == ~= < <= > >=
    Unary,   // - (arithmetic negation)
    Not,
    Concat,
    Table,
    Function,
    And,
    Or,
    None, // no operand at all: the tail of a comparison used as a value
}

/// A node of an expression. `line` is the line of the instruction that
/// materialised the node, which the compiler files under the token consumed
/// right after the node: a leaf or an index carries the line its last token
/// (or the delimiter behind it) is on, an operator node the line of the last
/// token of its right operand. Zero when no instruction stands for the node.
#[derive(Debug, Clone)]
struct Expr {
    kind: ExprKind,
    text: String, // name, string value or operator
    number: f64,
    kids: Vec<Expr>, // operands, arguments or items
    multret: bool,   // a call that hands on all of its results
    line: i32,
}

impl Default for Expr {
    fn default() -> Self {
        Self::make(ExprKind::Nil, "")
    }
}

impl Expr {
    fn make(kind: ExprKind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
            number: 0.0,
            kids: Vec::new(),
            multret: false,
            line: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StmtKind {
    Call,
    Assign,
    Local,
    Return,
    If,
    While,
    Repeat,
    ForNum,
    ForGen,
    Break,
}

#[derive(Debug, Clone)]
struct Stmt {
    kind: StmtKind,
    line: i32,              // line of the first instruction
    last_line: i32,         // line of the instruction that ends it (its last token)
    targets: Vec<Expr>,     // Assign
    names: Vec<String>,     // Local, ForNum (the loop variable)
    values: Vec<Expr>,      // Call, Assign, Local, Return, ForNum
    conds: Vec<Expr>,       // If (one per branch), While, Repeat
    cond_lines: Vec<i32>,   // If: line of each condition
    blocks: Vec<Vec<Stmt>>, // If: one per branch plus the else part
    /// If: for each branch, the line of the jump that closes it (the token
    /// consumed last before `else` or `elseif` gave it that line); 0 for a
    /// branch nothing jumps out of.
    close_lines: Vec<i32>,
    has_else: bool,
}

impl Stmt {
    fn new(kind: StmtKind, line: i32) -> Self {
        Self {
            kind,
            line,
            last_line: line,
            targets: Vec::new(),
            names: Vec::new(),
            values: Vec::new(),
            conds: Vec::new(),
            cond_lines: Vec::new(),
            blocks: Vec::new(),
            close_lines: Vec::new(),
            has_else: false,
        }
    }
}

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

/// Tokens placed on absolute lines. A token asked for a line beyond the
/// current one starts that line; any other token continues the current line.
/// Only the lines that hold text are kept, the blank ones between them come
/// back in `text()`.
#[derive(Debug)]
struct Writer {
    lines: Vec<(i32, String)>, // line number and text, ascending
    current: i32,
    fresh: bool,
    glue: bool,
}

impl Default for Writer {
    fn default() -> Self {
        Self {
            lines: Vec::new(),
            current: 0,
            fresh: true,
            glue: false,
        }
    }
}

impl Writer {
    /// Makes sure the next token starts no earlier than `line`.
    fn advance(&mut self, line: i32) {
        if self.lines.is_empty() {
            self.current = line.max(1);
            self.lines.push((self.current, String::new()));
            self.fresh = true;
        } else if line > self.current {
            self.lines.push((line, String::new()));
            self.current = line;
            self.fresh = true;
        }
    }

    fn put(&mut self, text: &str, line: i32, depth: i32) {
        self.advance(line);
        let target = &mut self.lines.last_mut().expect("advanced to a line").1;
        if self.fresh {
            target.push_str(&" ".repeat((depth * 4) as usize));
        } else if !self.glue && !closes(text) {
            target.push(' ');
        }
        target.push_str(text);
        self.fresh = false;
        self.glue = opens(text);
    }

    /// No space in front of the next token.
    fn glue(&mut self) {
        self.glue = true;
    }

    fn current(&self) -> i32 {
        self.current
    }

    fn text(&self) -> String {
        let mut out = String::new();
        let mut next = 1;
        for (number, line) in &self.lines {
            for _ in 0..(number - next) {
                out.push('\n');
            }
            out.push_str(line);
            out.push('\n');
            next = number + 1;
        }
        out
    }
}

fn opens(t: &str) -> bool {
    matches!(t, "(" | "[" | "{" | ".")
}

fn closes(t: &str) -> bool {
    matches!(t, ")" | "]" | "}" | "," | "." | ";")
}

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
