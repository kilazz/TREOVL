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
    Method, // `table:name` before a call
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

impl<'a> Decompiler<'a> {
    fn new(f: &'a LuaFunction) -> Result<Self> {
        let code: Vec<Instruction> = f.code.iter().map(|&w| decode_instruction(w)).collect();
        let mut d = Self {
            f,
            code,
            local_reg: Vec::new(),
            reg: Vec::new(),
            value_dest: -1,
            w: Writer::default(),
            depth: 0,
            child_text: Vec::new(),
            skip: 0,
        };
        d.check_opcodes()?;
        d.check_lines()?;
        d.assign_local_registers();
        d.reg = vec![Pending::default(); 256];
        d.child_text =
            d.f.children
                .iter()
                .map(decompile_closure_function)
                .collect::<Result<Vec<_>>>()?;
        Ok(d)
    }

    fn run(&mut self) -> Result<String> {
        let n = self.size();
        if n == 0 {
            bail!("the function has no code");
        }
        // The compiler ends every function with RETURN 0 1 0; that one is
        // implicit, any other RETURN is a statement.
        let last = *self.at(n - 1)?;
        let mut end = n;
        if last.op() == OpCode::Return && last.a == 0 && last.b == 1 {
            end = n - 1;
        }
        let body = self.parse_block(0, end, -1)?;
        let return_line = if end < n { self.line(n - 1) } else { -1 };
        Ok(self.emit(&body, return_line))
    }

    // --- the byte code -----------------------------------------------------

    fn size(&self) -> i32 {
        self.code.len() as i32
    }

    /// The instruction at `pc`. Jump targets and register numbers come from
    /// the byte code, so every access is checked before it reads.
    fn at(&self, pc: i32) -> Result<&Instruction> {
        if pc < 0 || pc >= self.size() {
            bail!("pc {} lies outside the {} instructions", pc, self.size());
        }
        Ok(&self.code[pc as usize])
    }

    /// The instruction at `pc` when it exists, for the probes that a caller
    /// guards with a range check.
    fn ins(&self, pc: i32) -> Option<&Instruction> {
        if pc < 0 {
            None
        } else {
            self.code.get(pc as usize)
        }
    }

    fn op_at(&self, pc: i32) -> Option<OpCode> {
        self.ins(pc).map(|i| i.op())
    }

    fn line(&self, pc: i32) -> i32 {
        if pc >= 0 {
            self.f.line_info.get(pc as usize).copied().unwrap_or(0)
        } else {
            0
        }
    }

    /// The compiler runs `pc` past the instruction before it jumps, so a jump
    /// goes to the instruction behind the offset, not on it.
    fn jump_target(&self, pc: i32) -> i32 {
        match self.ins(pc) {
            Some(in_) => pc + 1 + in_.sbx,
            None => pc + 1,
        }
    }

    fn is_load_bool(&self, pc: i32, value: u16, skip: u16) -> bool {
        matches!(self.ins(pc), Some(in_) if in_.op() == OpCode::LoadBool && in_.b == value && in_.c == skip)
    }

    /// A jump that is not the second half of a test.
    fn is_plain_jump(&self, pc: i32) -> bool {
        self.op_at(pc) == Some(OpCode::Jmp)
            && !(pc > 0 && self.op_at(pc - 1).map(is_test).unwrap_or(false))
    }

    /// Where a chain of plain forward jumps starting at `pc` ends up. The
    /// compiler threads a jump that would land on a jump it is about to code
    /// straight through it, so a target is often the far end of such a chain
    /// rather than the place the code structure points at. Only forward jumps
    /// take part: a loop's jump back is patched on its own.
    fn chain_end(&self, pc: i32) -> i32 {
        let mut p = pc;
        for _ in 0..64 {
            if !self.is_plain_jump(p) || self.jump_target(p) <= p {
                break;
            }
            p = self.jump_target(p);
        }
        p
    }

    /// Whether a jump to `target` stands for the place `expected`: either it
    /// lands there, or `expected` holds a plain jump that leads to `target`.
    fn means(&self, target: i32, expected: i32) -> bool {
        target == expected || (self.is_plain_jump(expected) && self.chain_end(expected) == target)
    }

    /// The places a jump to `target` can stand for, from `from` on and up to
    /// the end of the block (a jump standing right at the end belongs to the
    /// enclosing statement and may have absorbed the jumps out of this one),
    /// nearest first: every plain jump on the way that leads to the target,
    /// and the target itself.
    fn meanings(&self, target: i32, from: i32, end: i32) -> Vec<i32> {
        let mut out = Vec::new();
        let mut over_nothing = Vec::new(); // a jump to the next instruction is an empty else part first
        let mut p = from;
        while p < target && p <= end {
            if self.is_plain_jump(p) && self.chain_end(p) == target {
                if self.jump_target(p) == p + 1 {
                    over_nothing.push(p);
                } else {
                    out.push(p);
                }
            }
            p += 1;
        }
        if target <= end {
            out.push(target);
        }
        out.extend(over_nothing);
        out
    }

    /// The text keeps every statement on the line it came from, so a line far
    /// beyond any script (the game's go up to 1 135) is broken line info, not
    /// a reason to write that many blank lines.
    fn check_lines(&self) -> Result<()> {
        for (pc, &line) in self.f.line_info.iter().enumerate() {
            if !(0..=K_MAX_LINE).contains(&line) {
                bail!(
                    "line {} at pc {} is not a source line (0..{})",
                    line,
                    pc,
                    K_MAX_LINE
                );
            }
        }
        Ok(())
    }

    fn check_opcodes(&self) -> Result<()> {
        for pc in 0..self.size() {
            let in_ = *self.at(pc)?;
            if !in_.known() {
                bail!("unknown opcode {} at pc {}", in_.opcode, pc);
            }
            match in_.op() {
                OpCode::SetListO
                | OpCode::Close => {
                    bail!("opcode {} not used by the game (pc {})", in_.name(), pc)
                }
                _ => {}
            }
            if in_.op() == OpCode::Jmp || in_.op() == OpCode::ForLoop {
                let target = self.jump_target(pc);
                if target < 0 || target > self.size() {
                    bail!("jump at pc {} leaves the function", pc);
                }
            }
        }
        Ok(())
    }

    // --- locals ------------------------------------------------------------

    /// Locals form a stack: the register of one is the number of locals that
    /// are still alive when it starts, which is the count of earlier ones
    /// whose range reaches its first instruction. A range that ends exactly
    /// there still counts: every declaration emits code, so an earlier local
    /// that had gone out of scope before it would have ended earlier.
    fn assign_local_registers(&mut self) {
        let n = self.f.locals.len();
        self.local_reg = vec![0; n];
        for (i, local) in self.f.locals.iter().enumerate() {
            let mut reg = 0;
            for other in &self.f.locals[..i] {
                if other.start_pc <= local.start_pc && local.start_pc <= other.end_pc {
                    reg += 1;
                }
            }
            self.local_reg[i] = reg;
        }
    }

    /// The local that owns `reg` at `pc`, if any.
    fn local_at(&self, reg: i32, pc: i32) -> Option<usize> {
        self.f
            .locals
            .iter()
            .enumerate()
            .find(|(i, local)| {
                self.local_reg[*i] == reg && local.start_pc <= pc && pc < local.end_pc
            })
            .map(|(i, _)| i)
    }

    fn locals_starting_at(&self, pc: i32) -> Vec<usize> {
        self.f
            .locals
            .iter()
            .enumerate()
            .filter(|(_, local)| local.start_pc == pc)
            .map(|(i, _)| i)
            .collect()
    }

    fn local_starts_at(&self, pc: i32) -> bool {
        self.f.locals.iter().any(|local| local.start_pc == pc)
    }

    /// Whether the instruction at `pc` writes a register a local owns there.
    fn writes_local(&self, pc: i32) -> bool {
        let Some(in_) = self.ins(pc) else {
            return false;
        };
        match in_.op() {
            OpCode::LoadK
            | OpCode::LoadBool
            | OpCode::GetGlobal
            | OpCode::GetTable
            | OpCode::Move
            | OpCode::NewTable
            | OpCode::Add
            | OpCode::Sub
            | OpCode::Mul
            | OpCode::Div
            | OpCode::Unm
            | OpCode::Not
            | OpCode::Concat => self.local_at(in_.a as i32, pc).is_some(),
            OpCode::LoadNil => {
                (in_.a as i32..=in_.b as i32).any(|r| self.local_at(r, pc).is_some())
            }
            _ => false,
        }
    }

    /// Instructions that only produce a value into a register, as opposed to
    /// the ones that end a statement or steer the control flow.
    fn is_value_instruction(&self, pc: i32) -> bool {
        let Some(in_) = self.ins(pc) else {
            return false;
        };
        match in_.op() {
            OpCode::LoadK
            | OpCode::LoadNil
            | OpCode::GetGlobal
            | OpCode::GetTable
            | OpCode::Move
            | OpCode::NewTable
            | OpCode::SetList
            | OpCode::Add
            | OpCode::Sub
            | OpCode::Mul
            | OpCode::Div
            | OpCode::Unm
            | OpCode::Not
            | OpCode::Concat => true,
            OpCode::LoadBool => in_.c == 0,
            OpCode::Call => in_.c != 1,
            _ => false,
        }
    }

    /// A value instruction that belongs to the statement still being built:
    /// it writes a temporary and declares no local.
    fn continues_statement(&self, pc: i32) -> bool {
        self.is_value_instruction(pc) && !self.writes_local(pc) && !self.local_starts_at(pc + 1)
    }

    // --- registers ---------------------------------------------------------

    /// A constant as an expression; `ln` is the line of the instruction that
    /// loads it, 0 for an RK operand that no instruction stands for.
    fn constant(&self, index: usize, pc: i32, ln: i32) -> Result<Expr> {
        let Some(k) = self.f.constants.get(index) else {
            bail!("constant {} out of range at pc {}", index, pc);
        };
        let mut e = Expr::make(ExprKind::Nil, "");
        e.line = ln;
        match k {
            LuaConstant::Nil => e.kind = ExprKind::Nil,
            LuaConstant::Bool(value) => {
                e.kind = if *value {
                    ExprKind::True
                } else {
                    ExprKind::False
                };
            }
            LuaConstant::Number(number) => {
                if *number < 0.0 {
                    // A negative numeral is the unary minus of a positive one;
                    // the compiler folds it, adding both to the constant table.
                    e.kind = ExprKind::Unary;
                    let mut positive = Expr::make(ExprKind::Number, "");
                    positive.number = -*number;
                    e.kids.push(positive);
                } else {
                    e.kind = ExprKind::Number;
                    e.number = *number;
                }
            }
            LuaConstant::String(text) => {
                e.kind = ExprKind::String;
                e.text = text.clone();
            }
        }
        Ok(e)
    }

    fn global_name(&self, index: usize, pc: i32) -> Result<String> {
        let k = self.constant(index, pc, 0)?;
        if k.kind != ExprKind::String {
            bail!("the name of a global is not a string at pc {}", pc);
        }
        if !is_identifier(&k.text) {
            // One chunk of the game had a letter of a name zeroed in the byte
            // code by hand; no source spells such a global.
            bail!(
                "the name of global {} is not an identifier at pc {}",
                index,
                pc
            );
        }
        Ok(k.text)
    }

    /// Takes the value of a register: the local that owns it, or the pending
    /// value an earlier instruction left there, which is consumed.
    fn take_register(&mut self, reg: i32, pc: i32) -> Result<Expr> {
        if let Some(local) = self.local_at(reg, pc) {
            return Ok(Expr::make(
                ExprKind::Local,
                self.f.locals[local].name.clone(),
            ));
        }
        let p = self.reg_at(reg)?;
        if !p.valid {
            bail!("register {} holds no value at pc {}", reg, pc);
        }
        if p.call_base >= 0 {
            bail!(
                "register {} is a further result of a call at pc {}",
                reg,
                pc
            );
        }
        Ok(std::mem::take(p).expr)
    }

    /// The value a store takes out of `reg`: a further result of a call has
    /// no expression of its own, the call before it stands for all of them.
    fn take_stored(&mut self, reg: i32, pc: i32) -> Result<Option<Expr>> {
        let p = self.reg_at(reg)?;
        if p.valid && p.call_base >= 0 {
            *p = Pending::default();
            return Ok(None);
        }
        Ok(Some(self.take_register(reg, pc)?))
    }

    /// An RK operand: a constant from 250 on, a register below.
    fn take_rk(&mut self, value: u16, pc: i32) -> Result<Expr> {
        if value >= MAX_STACK {
            self.constant((value - MAX_STACK) as usize, pc, 0)
        } else {
            self.take_register(value as i32, pc)
        }
    }

    fn reg_at(&mut self, reg: i32) -> Result<&mut Pending> {
        if reg < 0 || reg as usize >= self.reg.len() {
            bail!(
                "register {} lies outside the {} registers",
                reg,
                self.reg.len()
            );
        }
        Ok(&mut self.reg[reg as usize])
    }

    fn set_register(&mut self, reg: i32, expr: Expr, results: i32) -> Result<()> {
        let p = self.reg_at(reg)?;
        *p = Pending::default();
        p.expr = expr;
        p.valid = true;
        for i in 1..results {
            let more = self.reg_at(reg + i)?;
            *more = Pending {
                expr: Expr::make(ExprKind::Nil, ""),
                valid: true,
                call_base: reg,
            };
        }
        Ok(())
    }

    /// The pending temporaries from `first` upwards, in register order, as the
    /// arguments of an open call or the values of an open return take them.
    fn take_from(&mut self, first: i32, pc: i32) -> Result<Vec<Expr>> {
        let mut out = Vec::new();
        let mut reg = first;
        while reg >= 0 && (reg as usize) < self.reg.len() && self.reg[reg as usize].valid {
            if self.reg[reg as usize].call_base >= 0 {
                reg += 1;
                continue;
            }
            out.push(self.take_register(reg, pc)?);
            reg += 1;
        }
        Ok(out)
    }

    fn expect_no_pending(&self, pc: i32) -> Result<()> {
        for (reg, p) in self.reg.iter().enumerate() {
            if p.valid {
                bail!("register {} is left holding a value at pc {}", reg, pc);
            }
        }
        Ok(())
    }

    fn lowest_pending(&self) -> i32 {
        self.reg
            .iter()
            .position(|p| p.valid)
            .map(|i| i as i32)
            .unwrap_or(-1)
    }

    /// Gives `e` the line of the instruction that consumed it when nothing
    /// materialised it on its own.
    fn hint_line(e: &mut Expr, ln: i32) {
        if e.line == 0 {
            e.line = ln;
        }
    }

    // --- one instruction ---------------------------------------------------

    fn leaf(kind: ExprKind, ln: i32) -> Expr {
        let mut e = Expr::make(kind, "");
        e.line = ln;
        e
    }

    fn assign_local(&mut self, reg: i32, value: Expr, pc: i32, ln: i32) -> Result<Option<Stmt>> {
        let Some(local) = self.local_at(reg, pc) else {
            self.set_register(reg, value, 1)?;
            return Ok(None);
        };
        let mut s = Stmt::new(StmtKind::Assign, ln);
        s.targets.push(Expr::make(
            ExprKind::Local,
            self.f.locals[local].name.clone(),
        ));
        s.values.push(value);
        Ok(Some(s))
    }

    /// Runs the value instruction at `pc` into the registers. Stores into a
    /// local and other statement ends return the statement.
    fn step(&mut self, pc: i32) -> Result<Option<Stmt>> {
        if self.skip > 0 {
            self.skip -= 1;
            return Ok(None);
        }
        let in_ = *self.at(pc)?;
        let ln = self.line(pc);

        match in_.op() {
            OpCode::Move => {
                // A copy out of a local into a temporary, or a store into a local.
                if let Some(local) = self.local_at(in_.a as i32, pc) {
                    let mut s = Stmt::new(StmtKind::Assign, ln);
                    s.targets.push(Expr::make(
                        ExprKind::Local,
                        self.f.locals[local].name.clone(),
                    ));
                    if let Some(value) = self.take_stored(in_.b as i32, pc)? {
                        s.values.push(value);
                    }
                    return Ok(Some(s));
                }
                if self.local_at(in_.b as i32, pc).is_none() {
                    bail!("MOVE between two temporaries at pc {}", pc);
                }
                let mut copy = self.take_register(in_.b as i32, pc)?;
                copy.line = ln;
                self.set_register(in_.a as i32, copy, 1)?;
                Ok(None)
            }
            OpCode::LoadK => {
                let value = self.constant(in_.bx as usize, pc, ln)?;
                self.assign_local(in_.a as i32, value, pc, ln)
            }
            OpCode::LoadBool => {
                if in_.c != 0 {
                    bail!(
                        "LOADBOOL that skips an instruction outside a comparison at pc {}",
                        pc
                    );
                }
                let value = Self::leaf(
                    if in_.b != 0 {
                        ExprKind::True
                    } else {
                        ExprKind::False
                    },
                    ln,
                );
                self.assign_local(in_.a as i32, value, pc, ln)
            }
            OpCode::LoadNil => {
                if self.local_at(in_.a as i32, pc).is_some() {
                    if in_.b as i32 != in_.a as i32 {
                        bail!("LOADNIL over several locals at pc {}", pc);
                    }
                    let value = Self::leaf(ExprKind::Nil, ln);
                    return self.assign_local(in_.a as i32, value, pc, ln);
                }
                for reg in in_.a as i32..=in_.b as i32 {
                    let value = Self::leaf(ExprKind::Nil, ln);
                    self.set_register(reg, value, 1)?;
                }
                Ok(None)
            }
            OpCode::GetGlobal => {
                let mut e = Expr::make(ExprKind::Global, self.global_name(in_.bx as usize, pc)?);
                e.line = ln;
                self.assign_local(in_.a as i32, e, pc, ln)
            }
            OpCode::GetTable => {
                let mut e = Self::leaf(ExprKind::Index, ln);
                let table = self.take_register(in_.b as i32, pc)?;
                let key = self.take_rk(in_.c, pc)?;
                e.kids.push(table);
                e.kids.push(key);
                self.assign_local(in_.a as i32, e, pc, ln)
            }
            OpCode::NewTable => {
                let mut e = Self::leaf(ExprKind::Table, ln);
                e.line = 0; // the closing brace is placed by SETLIST, or follows the items
                self.assign_local(in_.a as i32, e, pc, ln)
            }
            OpCode::SetTable => {
                let mut target = Self::leaf(ExprKind::Index, ln);
                let table = self.take_register(in_.a as i32, pc)?;
                let key = self.take_rk(in_.b, pc)?;
                let value = self.take_rk(in_.c, pc)?;
                target.kids.push(table);
                target.kids.push(key);
                let mut s = Stmt::new(StmtKind::Assign, ln);
                s.targets.push(target);
                s.values.push(value);
                Ok(Some(s))
            }
            OpCode::SetList => {
                {
                    let table = self.reg_at(in_.a as i32)?;
                    if !table.valid || table.expr.kind != ExprKind::Table {
                        bail!("SETLIST without a table under construction at pc {}", pc);
                    }
                }
                let count = (in_.bx % K_FIELDS_PER_FLUSH) as i32 + 1;
                let mut items = Vec::with_capacity(count as usize);
                for i in 1..=count {
                    items.push(self.take_register(in_.a as i32 + i, pc)?);
                }
                let table = self.reg_at(in_.a as i32)?;
                table.expr.kids.extend(items);
                table.expr.line = ln;
                Ok(None)
            }
            OpCode::Add | OpCode::Sub | OpCode::Mul | OpCode::Div => {
                const OPS: [&str; 4] = ["+", "-", "*", "/"];
                let mut e = Self::leaf(ExprKind::Binary, ln);
                e.text = OPS[(in_.opcode - OpCode::Add as u8) as usize].to_string();
                let left = self.take_rk(in_.b, pc)?;
                let right = self.take_rk(in_.c, pc)?;
                e.kids.push(left);
                e.kids.push(right);
                self.assign_local(in_.a as i32, e, pc, ln)
            }
            OpCode::Pow => {
                let mut e = Self::leaf(ExprKind::Binary, ln);
                e.text = "^".to_string();
                let left = self.take_rk(in_.b, pc)?;
                let right = self.take_rk(in_.c, pc)?;
                e.kids.push(left);
                e.kids.push(right);
                self.assign_local(in_.a as i32, e, pc, ln)
            }
            OpCode::Unm => {
                let mut e = Self::leaf(ExprKind::Unary, ln);
                let value = self.take_register(in_.b as i32, pc)?;
                e.kids.push(value);
                self.assign_local(in_.a as i32, e, pc, ln)
            }
            OpCode::Not => {
                let mut e = Self::leaf(ExprKind::Not, ln);
                let value = self.take_register(in_.b as i32, pc)?;
                e.kids.push(value);
                self.assign_local(in_.a as i32, e, pc, ln)
            }
            OpCode::Concat => {
                let mut e = Self::leaf(ExprKind::Concat, ln);
                for reg in in_.b as i32..=in_.c as i32 {
                    let value = self.take_register(reg, pc)?;
                    e.kids.push(value);
                }
                self.assign_local(in_.a as i32, e, pc, ln)
            }
            OpCode::GetUpval => {
                let name = self
                    .f
                    .upvalues
                    .get(in_.b as usize)
                    .cloned()
                    .unwrap_or_else(|| format!("upvalue{}", in_.b));
                let mut e = Expr::make(ExprKind::Local, name);
                e.line = ln;
                self.assign_local(in_.a as i32, e, pc, ln)
            }
            OpCode::SetUpval => {
                let name = self
                    .f
                    .upvalues
                    .get(in_.b as usize)
                    .cloned()
                    .unwrap_or_else(|| format!("upvalue{}", in_.b));
                let mut s = Stmt::new(StmtKind::Assign, ln);
                s.targets.push(Expr::make(ExprKind::Local, name));
                if let Some(value) = self.take_stored(in_.a as i32, pc)? {
                    s.values.push(value);
                }
                Ok(Some(s))
            }
            OpCode::Closure => {
                let child_index = in_.bx as usize;
                let text = self
                    .child_text
                    .get(child_index)
                    .cloned()
                    .unwrap_or_else(|| "function() end".to_string());
                let n_upvalues = self
                    .f
                    .children
                    .get(child_index)
                    .map(|c| c.num_upvalues as i32)
                    .unwrap_or(0);
                let mut e = Expr::make(ExprKind::Function, "");
                e.text = text;
                e.line = ln;
                self.set_register(in_.a as i32, e, 1)?;
                self.skip = n_upvalues as usize;
                Ok(None)
            }
            OpCode::Self_ => {
                // SELF A B C: R(A) is the method, R(A+1) the receiver passed
                // as the first argument of the CALL that follows.
                let mut method = Self::leaf(ExprKind::Method, ln);
                let table = self.take_register(in_.b as i32, pc)?;
                let key = self.take_rk(in_.c, pc)?;
                method.kids.push(table.clone());
                method.kids.push(key);
                self.set_register(in_.a as i32, method, 1)?;
                self.set_register(in_.a as i32 + 1, table, 1)?;
                Ok(None)
            }
            OpCode::Call | OpCode::TailCall => {
                // TAILCALL is CALL with `C = 0` followed by RETURN; putting the
                // multret call into its register lets RETURN spell `return f()`.
                let mut call = Expr::make(ExprKind::Call, ""); // filed under the line of `(`, not its last token
                let is_method = self.reg_at(in_.a as i32)?.expr.kind == ExprKind::Method;
                let function = self.take_register(in_.a as i32, pc)?;
                call.kids.push(function);
                if in_.b == 0 {
                    // Open call: the arguments run up to the top of the stack,
                    // the last of them a call handing on all of its results.
                    let args = self.take_from(in_.a as i32 + 1, pc)?;
                    if args.last().map(|a| a.multret) != Some(true) {
                        bail!("open CALL without an open argument at pc {}", pc);
                    }
                    call.kids.extend(args);
                } else {
                    for reg in (in_.a as i32 + 1)..(in_.a as i32 + in_.b as i32) {
                        let arg = self.take_register(reg, pc)?;
                        call.kids.push(arg);
                    }
                }
                // SELF put the receiver first; `t:m(args)` passes it implicitly.
                if is_method && call.kids.len() > 1 {
                    call.kids.remove(1);
                }
                if in_.c == 1 {
                    let mut s = Stmt::new(StmtKind::Call, ln);
                    s.values.push(call);
                    return Ok(Some(s));
                }
                call.multret = in_.c == 0;
                let results = if in_.c == 0 { 1 } else { in_.c as i32 - 1 };
                self.set_register(in_.a as i32, call, results)?;
                Ok(None)
            }
            OpCode::SetGlobal => {
                let mut s = Stmt::new(StmtKind::Assign, ln);
                s.targets.push(Expr::make(
                    ExprKind::Global,
                    self.global_name(in_.bx as usize, pc)?,
                ));
                if let Some(value) = self.take_stored(in_.a as i32, pc)? {
                    s.values.push(value);
                }
                Ok(Some(s))
            }
            OpCode::Return => {
                let mut s = Stmt::new(StmtKind::Return, ln);
                if in_.b == 0 {
                    s.values = self.take_from(in_.a as i32, pc)?;
                } else {
                    for reg in in_.a as i32..(in_.a as i32 + in_.b as i32 - 1) {
                        let value = self.take_register(reg, pc)?;
                        s.values.push(value);
                    }
                }
                Ok(Some(s))
            }
            _ => bail!("unexpected {} at pc {}", in_.name(), pc),
        }
    }

    // --- statements --------------------------------------------------------

    /// The statements of [start, end). `loop_exit` is where a break of the
    /// enclosing loop jumps to, -1 outside loops.
    fn parse_block(&mut self, start: i32, end: i32, loop_exit: i32) -> Result<Vec<Stmt>> {
        let mut out = Vec::new();
        let mut pc = start;
        while pc < end {
            let next = self.parse_statement(pc, end, loop_exit, &mut out)?;
            if next <= pc {
                bail!("no progress at pc {}", pc);
            }
            pc = next;
        }
        self.expect_no_pending(end)?;
        Ok(out)
    }

    /// One statement starting at `pc`, whatever its kind; returns the pc
    /// behind it. A statement begins with the code of its first operands, so
    /// the shape is read off what follows that code.
    fn parse_statement(
        &mut self,
        pc: i32,
        end: i32,
        loop_exit: i32,
        out: &mut Vec<Stmt>,
    ) -> Result<i32> {
        let in_ = *self.at(pc)?;
        if in_.op() == OpCode::Jmp {
            if self.jump_target(pc) > pc && self.while_end(pc, end) >= 0 {
                return self.parse_while(pc, end, out);
            }
            if loop_exit >= 0 && self.means(self.jump_target(pc), loop_exit) {
                out.push(Stmt::new(StmtKind::Break, self.line(pc)));
                return Ok(pc + 1);
            }
            if self.jump_target(pc) > pc && self.jump_target(pc) <= end {
                // A plain jump over code: `if false then ... end` is the one
                // statement that leaves exactly this, and `if true then A
                // else B end` gives the same bytes.
                let mut s = Stmt::new(StmtKind::If, self.line(pc));
                s.conds.push(Expr::make(ExprKind::False, ""));
                s.cond_lines.push(s.line);
                let block = self.parse_block(pc + 1, self.jump_target(pc), loop_exit)?;
                s.blocks.push(block);
                s.close_lines.push(0);
                out.push(s);
                return Ok(self.jump_target(pc));
            }
            bail!("unexpected jump at pc {}", pc);
        }
        if in_.op() == OpCode::ForLoop {
            bail!("FORLOOP without its loop at pc {}", pc);
        }
        let until = self.repeat_end(pc, end);
        if until >= 0 {
            return self.parse_repeat(pc, until, out);
        }
        let header = self.for_header_from(pc, end);
        if header >= 0 {
            return self.parse_for(pc, header, out);
        }
        let tfor_header = self.tfor_header_from(pc, end);
        if tfor_header >= 0 {
            return self.parse_tfor(pc, tfor_header, out);
        }
        let units = self.scan_units(pc, end, true);
        if !units.is_empty() {
            let mut m = self.condition_length(&units);
            if m > 0 {
                m = self.nested_split(&units, m, end);
                return self.parse_if(pc, &units[..m], end, loop_exit, out);
            }
        }
        self.parse_simple(pc, end, out)
    }

    /// One plain statement starting at `start`: value instructions up to the
    /// store, call or return that ends it, plus the locals it declares.
    fn parse_simple(&mut self, start: i32, end: i32, out: &mut Vec<Stmt>) -> Result<i32> {
        let mut pc = start;
        while pc < end {
            let in_ = *self.at(pc)?;
            if is_test(in_.op()) && pc + 1 < end && self.at(pc + 1)?.op() == OpCode::Jmp {
                // A value built out of and/or or a comparison, inside the statement.
                pc = self.parse_value_logic(pc)?;
                if let Some(local) = self.local_at(self.value_dest, pc - 1) {
                    // The short circuit stored straight into a local: `x = x or y`.
                    let value = std::mem::take(&mut self.reg_at(self.value_dest)?.expr);
                    let mut s = Stmt::new(StmtKind::Assign, self.line(start));
                    s.last_line = self.line(pc - 1);
                    s.targets.push(Expr::make(
                        ExprKind::Local,
                        self.f.locals[local].name.clone(),
                    ));
                    s.values.push(value);
                    out.push(s);
                    self.declare_locals(pc, start, out)?;
                    return Ok(pc);
                }
                if self.declare_locals(pc, start, out)? {
                    return Ok(pc); // `local z = x and y`: the value went into the new local
                }
                continue;
            }
            let stmt = self.step(pc)?;
            pc += 1;
            if let Some(mut stmt) = stmt {
                stmt.line = self.line(start);
                if stmt.kind == StmtKind::Assign {
                    pc = self.gather_assignment(&mut stmt, pc, end)?;
                }
                out.push(stmt);
                self.declare_locals(pc, start, out)?;
                return Ok(pc);
            }
            if self.declare_locals(pc, start, out)? {
                return Ok(pc);
            }
        }
        bail!("the code ends in the middle of a statement at pc {}", pc)
    }

    /// Locals that start right at `pc` were declared by the statement that
    /// began at `start`; their initial values are the pending registers. A
    /// run of declarations without values shares one LOADNIL, so several
    /// statements may end here at once and come out as one.
    fn declare_locals(&mut self, pc: i32, start: i32, out: &mut Vec<Stmt>) -> Result<bool> {
        let locals = self.locals_starting_at(pc);
        if locals.is_empty() {
            return Ok(false);
        }
        let mut s = Stmt::new(StmtKind::Local, self.line(start));
        s.last_line = self.line(pc - 1);
        let mut all_nil = true;
        for &index in &locals {
            s.names.push(self.f.locals[index].name.clone());
        }
        for &index in &locals {
            let reg = self.local_reg[index];
            let p = self.reg_at(reg)?;
            if !p.valid {
                continue; // no initialiser at all
            }
            if p.call_base >= 0 {
                *p = Pending::default(); // a further result of the call before it
                continue;
            }
            all_nil = all_nil && p.expr.kind == ExprKind::Nil;
            let value = std::mem::take(&mut p.expr);
            p.valid = false;
            s.values.push(value);
        }
        if all_nil && s.values.len() == s.names.len() {
            s.values.clear(); // `local a, b` is the same LOADNIL as `local a, b = nil, nil`
        }
        out.push(s);
        Ok(true)
    }

    /// A store with temporaries still pending below it is one of several
    /// stores of a multiple assignment, written back to front.
    fn gather_assignment(&mut self, stmt: &mut Stmt, mut pc: i32, end: i32) -> Result<i32> {
        while self.lowest_pending() >= 0 && pc < end {
            let in_ = *self.at(pc)?;
            if in_.op() == OpCode::SetTable {
                let mut target = Self::leaf(ExprKind::Index, self.line(pc));
                let table = self.take_register(in_.a as i32, pc)?;
                let key = self.take_rk(in_.b, pc)?;
                target.kids.push(table);
                target.kids.push(key);
                let value = self.take_rk(in_.c, pc)?;
                stmt.values.insert(0, value);
                stmt.targets.insert(0, target);
                pc += 1;
                continue;
            }
            let (target, value_reg) = if in_.op() == OpCode::SetGlobal {
                (
                    Expr::make(ExprKind::Global, self.global_name(in_.bx as usize, pc)?),
                    in_.a as i32,
                )
            } else if in_.op() == OpCode::Move && self.local_at(in_.a as i32, pc).is_some() {
                let local = self.local_at(in_.a as i32, pc).expect("checked");
                (
                    Expr::make(ExprKind::Local, self.f.locals[local].name.clone()),
                    in_.b as i32,
                )
            } else if in_.op() == OpCode::SetUpval {
                let name = self
                    .f
                    .upvalues
                    .get(in_.b as usize)
                    .cloned()
                    .unwrap_or_else(|| format!("upvalue{}", in_.b));
                (Expr::make(ExprKind::Local, name), in_.a as i32)
            } else {
                bail!("values left pending after a store at pc {}", pc);
            };
            if let Some(value) = self.take_stored(value_reg, pc)? {
                stmt.values.insert(0, value);
            }
            stmt.targets.insert(0, target);
            pc += 1;
        }
        Ok(pc)
    }

    // --- conditions --------------------------------------------------------

    /// The run of tests starting at `pc`: each unit is its operand code, the
    /// test and the jump. Stops at the first instruction that cannot belong
    /// to a condition. With `skip_values` a test that only computes a value
    /// (and/or, a comparison turned into a boolean) counts as operand code
    /// together with everything up to the end of that value.
    fn scan_units(&self, pc: i32, end: i32, skip_values: bool) -> Vec<Unit> {
        let mut units = Vec::new();
        let mut start = pc;
        loop {
            let mut p = start;
            while p < end {
                if self.continues_statement(p) {
                    p += 1;
                    continue;
                }
                let mut value_end = None;
                if skip_values
                    && p + 1 < end
                    && self.op_at(p).map(is_test).unwrap_or(false)
                    && self.op_at(p + 1) == Some(OpCode::Jmp)
                {
                    value_end = self.value_logic_end(p);
                }
                match value_end {
                    Some(e) if e <= end => p = e,
                    _ => break,
                }
            }
            if p + 1 >= end
                || !self.op_at(p).map(is_test).unwrap_or(false)
                || self.op_at(p + 1) != Some(OpCode::Jmp)
            {
                break;
            }
            units.push(Unit {
                start,
                test_pc: p,
                jmp_pc: p + 1,
                target: self.jump_target(p + 1),
            });
            start = p + 2;
        }
        units
    }

    /// Where the value logic starting with the test at `p` ends, or nothing
    /// when the tests from `p` steer statements instead. The run of tests is
    /// a value when its farthest jump lands on the LOADBOOL pair (or right
    /// behind it), when a TEST stores into a register other than the one it
    /// tests, or when the code right before the farthest target still
    /// computes into a temporary.
    fn value_logic_end(&self, p: i32) -> Option<i32> {
        let mut start = p;
        let mut last_jump: i32;
        let mut fin = 0;
        let mut stores_elsewhere = false;
        loop {
            let mut q = start;
            while q < self.size() && self.continues_statement(q) {
                q += 1;
            }
            if q + 1 >= self.size()
                || !self.op_at(q).map(is_test).unwrap_or(false)
                || self.op_at(q + 1) != Some(OpCode::Jmp)
            {
                return None;
            }
            let target = self.jump_target(q + 1);
            if target <= q {
                return None; // a loop, never a value
            }
            last_jump = q + 1;
            fin = fin.max(target);
            let test = *self.ins(q)?;
            if test.op() == OpCode::Test && test.a as u16 != test.b {
                stores_elsewhere = true;
            }
            for r in (fin - 2)..=fin {
                if self.is_load_bool(r, 0, 1) && self.is_load_bool(r + 1, 1, 0) {
                    return Some(r + 2);
                }
            }
            if stores_elsewhere {
                return Some(fin);
            }
            if fin - 1 > last_jump
                && self.is_value_instruction(fin - 1)
                && !self.writes_local(fin - 1)
                && !self.local_starts_at(fin)
            {
                return Some(fin);
            }
            start = q + 2;
        }
    }

    /// How many of the scanned units form the condition of one `if`: the
    /// longest prefix whose jumps all go to the block that follows it, to the
    /// exit of the last unit, or to the start of a later unit of the prefix
    /// (not the very next one: a jump over nothing is an empty then part).
    fn condition_length(&self, units: &[Unit]) -> usize {
        for m in (1..=units.len()).rev() {
            let true_target = units[m - 1].jmp_pc + 1;
            let false_target = units[m - 1].target;
            if false_target < true_target {
                continue;
            }
            let mut ok = true;
            for i in 0..m.saturating_sub(1) {
                let t = units[i].target;
                if self.means(t, true_target) || t == false_target {
                    continue;
                }
                let mut internal = false;
                for unit in &units[(i + 2)..m] {
                    internal = internal || unit.start == t;
                }
                ok = internal;
                if !ok {
                    break;
                }
            }
            if ok {
                return m;
            }
        }
        0
    }

    /// `if a then if b then ... end end` compiles like `if a and b then`; the
    /// lines tell them apart. When the tests of a condition sit on different
    /// lines, have no else part and all fail to the same place, the outer if
    /// keeps the tests up to the line break and the rest becomes a nested
    /// statement. Returns how many units the outer if keeps.
    fn nested_split(&self, units: &[Unit], m: usize, end: i32) -> usize {
        let false_target = units[m - 1].target;
        let ends = self.meanings(false_target, units[m - 1].jmp_pc + 1, end);
        let f = ends.first().copied().unwrap_or(false_target);
        if f > units[m - 1].jmp_pc + 1 && self.is_plain_jump(f - 1) && self.jump_target(f - 1) >= f
        {
            return m; // an else part binds the whole condition together
        }
        for i in 0..m.saturating_sub(1) {
            if self.line(units[i + 1].start) <= self.line(units[i].test_pc) {
                continue;
            }
            let prefix = &units[..=i];
            if self.condition_length(prefix) != i + 1
                || prefix.last().map(|u| u.target) != Some(false_target)
            {
                return m;
            }
            for unit in &units[(i + 1)..m] {
                if unit.target != false_target {
                    return m;
                }
            }
            return i + 1;
        }
        m
    }

    /// The test of a unit as the condition under which its jump is taken
    /// (`jump` true) or is not taken.
    fn unit_condition(&mut self, u: &Unit, jump: bool) -> Result<Expr> {
        if u.test_pc < 0 {
            let mut e = Expr::make(
                if jump {
                    ExprKind::True
                } else {
                    ExprKind::False
                },
                "",
            );
            e.line = self.line(u.jmp_pc);
            return Ok(e);
        }
        let in_ = *self.at(u.test_pc)?;
        let pc = u.test_pc;
        if in_.op() == OpCode::Test {
            let mut operand = self.take_register(in_.b as i32, pc)?;
            Self::hint_line(&mut operand, self.line(pc));
            // TEST jumps when the truth of the register equals C.
            let positive = (in_.c != 0) == jump;
            if positive {
                return Ok(operand);
            }
            let mut e = Expr::make(ExprKind::Not, "");
            e.line = self.line(pc);
            e.kids.push(operand);
            return Ok(e);
        }
        let left = self.take_rk(in_.b, pc)?;
        let right = self.take_rk(in_.c, pc)?;
        // A comparison jumps when its result equals A.
        let holds = (in_.a != 0) == jump;
        let mut e = Expr::make(ExprKind::Compare, "");
        e.line = self.line(pc);
        if in_.op() == OpCode::Eq {
            e.text = if holds { "==" } else { "~=" }.to_string();
            e.kids.push(left);
            e.kids.push(right);
            return Ok(e);
        }
        // `a > b` is coded as `b < a`: the operand parsed first sits in the
        // lower register (or the earlier constant), so a right operand that
        // was evaluated first gives the swapped form back.
        let swapped = self.evaluated_before(in_.c, in_.b, pc);
        if swapped {
            e.text = if in_.op() == OpCode::Lt { ">" } else { ">=" }.to_string();
            e.kids.push(right);
            e.kids.push(left);
        } else {
            e.text = if in_.op() == OpCode::Lt { "<" } else { "<=" }.to_string();
            e.kids.push(left);
            e.kids.push(right);
        }
        if holds {
            return Ok(e);
        }
        let mut negated = Expr::make(ExprKind::Not, "");
        negated.line = self.line(pc);
        negated.kids.push(e);
        Ok(negated)
    }

    /// Whether RK operand `first` was evaluated before `second` at `pc`:
    /// registers by their number, constants by their first use.
    fn evaluated_before(&self, first: u16, second: u16, pc: i32) -> bool {
        let first_k = first >= MAX_STACK;
        let second_k = second >= MAX_STACK;
        if !first_k && !second_k {
            return first < second;
        }
        if first_k && second_k {
            return first < second; // constants are numbered in the order they were met
        }
        // One constant, one register: the constant came first when its index
        // is below every constant the register's code introduced.
        let k = if first_k { first } else { second };
        let reg = (if first_k { second } else { first }) as i32;
        let constant_first = match self.lowest_constant_before(reg, pc) {
            Some(lowest) => ((k - MAX_STACK) as i32) < lowest,
            None => false,
        };
        if first_k {
            constant_first
        } else {
            !constant_first
        }
    }

    /// The smallest constant index the instructions computing `reg` before
    /// `pc` refer to, scanning back over the current statement.
    fn lowest_constant_before(&self, reg: i32, pc: i32) -> Option<i32> {
        let mut lowest: Option<i32> = None;
        let mut p = pc - 1;
        while p >= 0 && self.is_value_instruction(p) {
            let in_ = *self.ins(p).expect("checked by is_value_instruction");
            if (in_.a as i32) < reg {
                break;
            }
            let k = match in_.op() {
                OpCode::LoadK | OpCode::GetGlobal => Some(in_.bx as i32),
                OpCode::GetTable => {
                    if in_.c >= MAX_STACK {
                        Some((in_.c - MAX_STACK) as i32)
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let Some(k) = k
                && lowest.is_none_or(|l| k < l)
            {
                lowest = Some(k);
            }
            p -= 1;
        }
        lowest
    }

    fn join(kind: ExprKind, left: Expr, right: Expr, ln: i32) -> Expr {
        // `x and true`, `x or false` and `x <op> nothing` are all just x.
        if right.kind == ExprKind::None
            || (kind == ExprKind::And && right.kind == ExprKind::True)
            || (kind == ExprKind::Or && right.kind == ExprKind::False)
        {
            return left;
        }
        let mut e = Expr::make(kind, "");
        e.line = ln;
        e.kids.push(left);
        e.kids.push(right);
        e
    }

    fn run_operands(&mut self, from: i32, to: i32) -> Result<()> {
        let mut p = from;
        while p < to {
            if self.op_at(p).map(is_test).unwrap_or(false)
                && p + 1 < to
                && self.op_at(p + 1) == Some(OpCode::Jmp)
            {
                p = self.parse_value_logic(p)?;
                continue;
            }
            if self.step(p)?.is_some() {
                bail!("a statement inside an expression at pc {}", p);
            }
            p += 1;
        }
        Ok(())
    }

    /// The outermost split of the units [first, last): the farthest later unit
    /// that a jump from inside the range lands on. Such a jump skips the rest
    /// of the left operand of an and/or, so the range reads as `left op right`
    /// with the split as the right operand's start. Returns `last` when the
    /// range is a plain chain; `when_true` tells whether the jumps into the
    /// split are taken on a true test (an `and`) or a false one (an `or`).
    fn outer_split(&self, units: &[Unit], first: usize, last: usize) -> (usize, bool) {
        let mut split = last;
        let mut when_true = false;
        for i in first..last {
            for j in (i + 1)..last {
                if units[j].start == units[i].target && (split == last || j > split) {
                    split = j;
                    when_true = self.jumps_when_true(&units[i]);
                }
            }
        }
        (split, when_true)
    }

    /// Runs the operand code of every unit of [first, last) and builds the
    /// condition they test: a jump to `true_target` means the whole condition
    /// is true, to `false_target` false. Falling off the last unit goes to
    /// `fallthrough`, one of the two targets. A jump to the start of a later
    /// unit splits the range into the two operands of an and/or.
    fn parse_units(
        &mut self,
        units: &[Unit],
        first: usize,
        last: usize,
        true_target: i32,
        false_target: i32,
        fallthrough: i32,
    ) -> Result<Expr> {
        if first == last {
            return Ok(Expr::make(
                if fallthrough == true_target {
                    ExprKind::True
                } else {
                    ExprKind::False
                },
                "",
            ));
        }
        let (split, when_true) = self.outer_split(units, first, last);
        if split < last {
            let at = units[split].start;
            let previous = &units[split - 1];
            let ln = self.line(if previous.test_pc >= 0 {
                previous.test_pc
            } else {
                previous.jmp_pc
            });
            if when_true {
                // `left and right`: the left operand is true when it reaches the split.
                let left = self.parse_units(units, first, split, at, false_target, at)?;
                let right =
                    self.parse_units(units, split, last, true_target, false_target, fallthrough)?;
                return Ok(Self::join(ExprKind::And, left, right, ln));
            }
            // `left or right`: the left operand is false when it reaches the split.
            let left = self.parse_units(units, first, split, true_target, at, at)?;
            let right =
                self.parse_units(units, split, last, true_target, false_target, fallthrough)?;
            return Ok(Self::join(ExprKind::Or, left, right, ln));
        }
        let u = units[first];
        self.run_operands(u.start, u.test_pc)?;
        let ln = self.line(if u.test_pc >= 0 { u.test_pc } else { u.jmp_pc });
        if self.means(u.target, true_target) {
            let jump = self.unit_condition(&u, true)?;
            let rest = self.parse_units(
                units,
                first + 1,
                last,
                true_target,
                false_target,
                fallthrough,
            )?;
            return Ok(Self::join(ExprKind::Or, jump, rest, ln));
        }
        if self.means(u.target, false_target) {
            let pass = self.unit_condition(&u, false)?;
            let rest = self.parse_units(
                units,
                first + 1,
                last,
                true_target,
                false_target,
                fallthrough,
            )?;
            return Ok(Self::join(ExprKind::And, pass, rest, ln));
        }
        bail!(
            "a condition jumps into the middle of its operands at pc {}",
            u.jmp_pc
        );
    }

    /// Whether the jump of a unit is taken when its test holds: C of a TEST,
    /// A of a comparison.
    fn jumps_when_true(&self, u: &Unit) -> bool {
        if u.test_pc < 0 {
            return true;
        }
        match self.ins(u.test_pc) {
            Some(in_) if in_.op() == OpCode::Test => in_.c != 0,
            Some(in_) => in_.a != 0,
            None => true,
        }
    }

    /// An `if` whose condition is the given units. Appends the statement and
    /// returns the pc behind the whole statement.
    fn parse_if(
        &mut self,
        pc: i32,
        units: &[Unit],
        end: i32,
        loop_exit: i32,
        out: &mut Vec<Stmt>,
    ) -> Result<i32> {
        let m = units.len();
        let then_start = units[m - 1].jmp_pc + 1;
        let target = units[m - 1].target;

        let mut s = Stmt::new(StmtKind::If, self.line(pc));
        let condition = self.parse_units(units, 0, m, then_start, target, then_start)?;
        s.conds.push(condition);
        s.cond_lines.push(self.line(pc));
        self.expect_no_pending(then_start)?;

        // The then part runs statement by statement until it reaches the
        // place the false jumps mean. That may be a jump right behind the
        // statement which the false jumps were threaded through, or the jump
        // over an else part, whose target the false jumps then land behind.
        let mut then_part = Vec::new();
        let mut p = then_start;
        let mut else_jump = -1;
        loop {
            if self.is_plain_jump(p)
                && self.means(target, p + 1)
                && !(loop_exit >= 0 && self.means(self.jump_target(p), loop_exit))
            {
                else_jump = p;
                break;
            }
            if self.means(target, p) {
                break;
            }
            if p >= end {
                bail!("the if at pc {} ends outside its block", pc);
            }
            let next = self.parse_statement(p, end, loop_exit, &mut then_part)?;
            if next <= p {
                bail!("no progress at pc {}", p);
            }
            p = next;
        }
        s.blocks.push(then_part);
        if else_jump < 0 {
            s.close_lines.push(0);
            out.push(s);
            return Ok(p);
        }
        s.close_lines.push(self.line(else_jump));

        // The else part runs from behind the jump to the place that jump means.
        let else_target = self.jump_target(else_jump);
        let mut else_part = Vec::new();
        p = else_jump + 1;
        while !self.means(else_target, p) {
            if p >= end {
                bail!(
                    "the else part at pc {} ends outside its block",
                    else_jump + 1
                );
            }
            let next = self.parse_statement(p, end, loop_exit, &mut else_part)?;
            if next <= p {
                bail!("no progress at pc {}", p);
            }
            p = next;
        }
        if else_part.len() == 1 && else_part[0].kind == StmtKind::If {
            // `else if ... end end` and `elseif ... end` are the same code.
            let nested = else_part.pop().expect("one statement");
            s.conds.extend(nested.conds);
            s.cond_lines.extend(nested.cond_lines);
            s.blocks.extend(nested.blocks);
            s.close_lines.extend(nested.close_lines);
            s.has_else = nested.has_else;
        } else {
            s.blocks.push(else_part);
            s.close_lines.push(0);
            s.has_else = true;
        }
        out.push(s);
        Ok(p)
    }

    /// End of the `while` whose entry jump is at `pc`: the jump goes forward
    /// to the condition, and the condition jumps back to the body behind the
    /// entry. Returns the pc behind the loop, -1 when this is no `while`.
    fn while_end(&self, pc: i32, end: i32) -> i32 {
        let cond = self.jump_target(pc);
        if cond <= pc || cond > end {
            return -1;
        }
        let mut last = -1;
        for p in cond..end {
            if self.op_at(p) == Some(OpCode::Jmp) && self.jump_target(p) == pc + 1 {
                last = p;
            }
        }
        if last >= 0 { last + 1 } else { -1 }
    }

    fn parse_while(&mut self, pc: i32, end: i32, out: &mut Vec<Stmt>) -> Result<i32> {
        let cond = self.jump_target(pc);
        let loop_end = self.while_end(pc, end);
        let mut s = Stmt::new(StmtKind::While, self.line(pc));
        let body = self.parse_block(pc + 1, cond, loop_end)?;
        s.blocks.push(body);
        let mut units = self.scan_units(cond, loop_end, true);
        if units.is_empty() && cond + 1 == loop_end && self.op_at(cond) == Some(OpCode::Jmp) {
            units.push(Unit {
                start: cond,
                test_pc: -1,
                jmp_pc: cond,
                target: self.jump_target(cond),
            });
        }
        if units.is_empty() || units.last().map(|u| u.jmp_pc + 1) != Some(loop_end) {
            bail!(
                "the condition of the while loop at pc {} does not fill its code",
                pc
            );
        }
        // The condition is coded after the body: true jumps back to the body,
        // false falls out of the loop.
        let condition = self.parse_units(&units, 0, units.len(), pc + 1, loop_end, loop_end)?;
        s.conds.push(condition);
        s.cond_lines.push(self.line(cond));
        s.last_line = self.line(loop_end - 1);
        self.expect_no_pending(loop_end)?;
        out.push(s);
        Ok(loop_end)
    }

    /// The last jump of [pc, end) that goes back to `pc`, which closes a
    /// `repeat ... until` starting here; -1 when there is none.
    fn repeat_end(&self, pc: i32, end: i32) -> i32 {
        let mut last = -1;
        for p in pc..end {
            if self.op_at(p) == Some(OpCode::Jmp) && self.jump_target(p) == pc {
                last = p;
            }
        }
        last
    }

    fn parse_repeat(&mut self, pc: i32, until: i32, out: &mut Vec<Stmt>) -> Result<i32> {
        let loop_end = until + 1;
        let mut s = Stmt::new(StmtKind::Repeat, self.line(pc));
        // The body runs up to the condition, which is the run of units that
        // ends with the jump at `until`; statements are read until it starts.
        let mut body = Vec::new();
        let mut p = pc;
        let mut units = Vec::new();
        while p < until {
            units = self.scan_units(p, loop_end, true);
            if !units.is_empty() && units.last().map(|u| u.jmp_pc) == Some(until) {
                break;
            }
            units.clear();
            let next = self.parse_statement(p, until, loop_end, &mut body)?;
            if next <= p {
                bail!("no progress at pc {}", p);
            }
            p = next;
        }
        if units.is_empty() {
            if p == until && self.op_at(until) == Some(OpCode::Jmp) {
                units.push(Unit {
                    start: until,
                    test_pc: -1,
                    jmp_pc: until,
                    target: pc,
                });
            } else {
                bail!(
                    "the condition of the repeat loop at pc {} was not found",
                    pc
                );
            }
        }
        s.blocks.push(body);
        // False jumps back to the body, true falls out.
        let condition = self.parse_units(&units, 0, units.len(), loop_end, pc, loop_end)?;
        s.conds.push(condition);
        s.cond_lines.push(self.line(units[0].start));
        s.last_line = self.line(until);
        self.expect_no_pending(loop_end)?;
        out.push(s);
        Ok(loop_end)
    }

    // --- numeric for -------------------------------------------------------

    /// The header of a numeric for that starts with the operand code at `pc`:
    /// the pc of its `SUB A A A+2`, which a jump to the FORLOOP follows, with
    /// the FORLOOP coming back to the instruction behind that jump. -1 when
    /// the statement is no for.
    fn for_header_from(&self, pc: i32, end: i32) -> i32 {
        let mut p = pc;
        while p < end && self.continues_statement(p) {
            let in_ = *self.ins(p).expect("checked by the loop condition");
            if in_.op() == OpCode::Sub
                && in_.a as u16 == in_.b
                && in_.c == in_.a as u16 + 2
                && p + 1 < end
                && self.op_at(p + 1) == Some(OpCode::Jmp)
            {
                let target = self.jump_target(p + 1);
                if target > p + 1 && target < self.size() {
                    let for_loop = *self.ins(target).expect("checked by the range");
                    if for_loop.op() == OpCode::ForLoop
                        && for_loop.a == in_.a
                        && self.jump_target(target) == p + 2
                    {
                        return p;
                    }
                }
            }
            p += 1;
        }
        -1
    }

    /// Detect a generic for whose TFORPREP sits at `header`, with the
    /// explist evaluation starting at `pc`. Returns `header` when the shape
    /// matches, -1 otherwise.
    fn tfor_header_from(&self, pc: i32, end: i32) -> i32 {
        let mut p = pc;
        while p < end && (self.continues_statement(p) || self.op_at(p) == Some(OpCode::TForPrep)) {
            if self.op_at(p) == Some(OpCode::TForPrep) {
                let tforloop_pc = self.jump_target(p);
                if tforloop_pc > p
                    && tforloop_pc < end
                    && self.op_at(tforloop_pc) == Some(OpCode::TForLoop)
                {
                    let jmp_pc = tforloop_pc + 1;
                    if jmp_pc < end
                        && self.op_at(jmp_pc) == Some(OpCode::Jmp)
                        && self.jump_target(jmp_pc) == p + 1
                    {
                        return p;
                    }
                }
            }
            p += 1;
        }
        -1
    }

    fn parse_for(&mut self, pc: i32, header: i32, out: &mut Vec<Stmt>) -> Result<i32> {
        self.run_operands(pc, header)?;
        let base = self.at(header)?.a as i32;
        let for_loop = self.jump_target(header + 1);
        let body_start = header + 2;
        let mut s = Stmt::new(StmtKind::ForNum, self.line(for_loop)); // the compiler files FORLOOP under the line of `for`
        s.last_line = self.line(header);
        let Some(var) = self.local_at(base, body_start) else {
            bail!(
                "the loop variable of the for at pc {} is not in the debug information",
                pc
            );
        };
        s.names.push(self.f.locals[var].name.clone());
        let init = self.take_register(base, header)?;
        let limit = self.take_register(base + 1, header)?;
        let step_value = self.take_register(base + 2, header)?;
        s.values.push(init);
        s.values.push(limit);
        // The default step is a LOADK of 1, the same code an explicit 1 gives.
        if !(step_value.kind == ExprKind::Number && step_value.number == 1.0) {
            s.values.push(step_value);
        }
        self.expect_no_pending(header)?;
        let body = self.parse_block(body_start, for_loop, for_loop + 1)?;
        s.blocks.push(body);
        out.push(s);
        Ok(for_loop + 1)
    }

    fn parse_tfor(&mut self, pc: i32, header: i32, out: &mut Vec<Stmt>) -> Result<i32> {
        self.run_operands(pc, header)?;
        let base = self.at(header)?.a as i32;
        let tforloop_pc = self.jump_target(header);
        let body_start = header + 1;
        let body_end = tforloop_pc;
        let tforloop = *self.at(tforloop_pc)?;
        let n_user = tforloop.c as i32 + 1; // number of loop variables
        let mut s = Stmt::new(StmtKind::ForGen, self.line(tforloop_pc));
        s.last_line = self.line(header);
        for i in 0..n_user {
            let reg = if i == 0 { base + 2 } else { base + 2 + i };
            let Some(var) = self.local_at(reg, body_start) else {
                bail!(
                    "the loop variable of the generic for at pc {} is not in the debug information",
                    pc
                );
            };
            s.names.push(self.f.locals[var].name.clone());
        }
        // The explist evaluates to n_user + 2 values (generator, state,
        // control and the extra loop-variable slots, padded with nil).
        // Collect the distinct expressions behind those registers,
        // skipping the further results of a single call and trailing nils.
        let mut explist: Vec<Expr> = Vec::new();
        for reg in base..(base + n_user + 2) {
            let p = self.reg_at(reg)?;
            if !p.valid {
                continue;
            }
            if p.call_base >= 0 {
                // A further result of the call already captured at its base.
                continue;
            }
            let e = self.take_register(reg, header)?;
            explist.push(e);
        }
        while explist.len() > 1 {
            if let Some(last) = explist.last()
                && last.kind == ExprKind::Nil
            {
                explist.pop();
                continue;
            }
            break;
        }
        // consume any registers still pending (further call results)
        for reg in base..(base + n_user + 2) {
            if let Ok(p) = self.reg_at(reg) {
                *p = Pending::default();
            }
        }
        s.values = explist;
        self.expect_no_pending(header)?;
        let body = self.parse_block(body_start, body_end, tforloop_pc + 2)?;
        s.blocks.push(body);
        out.push(s);
        Ok(tforloop_pc + 2)
    }

    // --- and/or and comparisons as values ----------------------------------

    /// A test met while a statement is still building its values: the units
    /// from `pc` compute a value with short circuits, possibly ending in the
    /// LOADBOOL pair that turns a comparison into true or false. Leaves the
    /// value in its register and returns the pc behind it.
    fn parse_value_logic(&mut self, pc: i32) -> Result<i32> {
        // The tests up to the end of the value; a test behind it belongs to
        // whatever the value is an operand of.
        let Some(value_end0) = self.value_logic_end(pc) else {
            bail!("no value logic at pc {}", pc);
        };
        let mut units = self.scan_units(pc, value_end0, false);
        if units.is_empty() {
            bail!("no value logic at pc {}", pc);
        }
        let mut fin = 0;
        for u in &units {
            fin = fin.max(u.target);
        }
        // The pair LOADBOOL reg 0 1 / LOADBOOL reg 1 0 sits right before the
        // farthest jump, or the farthest jump lands on one of the two.
        let mut true_label = -1;
        let mut false_label = -1;
        let search_start = fin - 2;
        let search_end = fin;
        for q in search_start..=search_end {
            if self.is_load_bool(q, 0, 1)
                && self.is_load_bool(q + 1, 1, 0)
                && self.ins(q).map(|i| i.a) == self.ins(q + 1).map(|i| i.a)
            {
                false_label = q;
                true_label = q + 1;
                fin = q + 2;
            }
        }
        // Only the units whose jumps stay inside this value belong to it.
        let mut count = 0;
        while count < units.len() && units[count].jmp_pc < fin {
            count += 1;
        }
        units.truncate(count);
        if units.is_empty() {
            bail!("no value logic at pc {}", pc);
        }
        // The operand code behind the last unit: up to the jump over the pair
        // (when the last operand is not a comparison) or up to `fin`.
        let mut value_end = if true_label >= 0 { false_label } else { fin };
        if true_label >= 0
            && value_end - 1 > units.last().map(|u| u.jmp_pc).unwrap_or(-1)
            && self.op_at(value_end - 1) == Some(OpCode::Jmp)
            && self.jump_target(value_end - 1) == fin
        {
            value_end -= 1;
        }
        let dest = if true_label >= 0 {
            self.at(true_label)?.a as i32
        } else if value_end > units.last().map(|u| u.jmp_pc).unwrap_or(-1) + 1 {
            self.at(value_end - 1)?.a as i32
        } else {
            let mut found = -1;
            for u in &units {
                if self.op_at(u.test_pc) == Some(OpCode::Test) && u.target == fin {
                    found = self.at(u.test_pc)?.a as i32;
                }
            }
            found
        };
        if dest < 0 {
            bail!("the value logic at pc {} has no destination register", pc);
        }
        let value = self.parse_value_units(
            &units,
            0,
            units.len(),
            fin,
            fin,
            true_label,
            false_label,
            value_end,
        )?;
        self.set_register(dest, value, 1)?;
        self.value_dest = dest;
        Ok(fin)
    }

    /// The value of the units [first, last). A TEST whose jump leaves the
    /// whole value keeps its operand as the result (and/or by C); `true_to`
    /// and `false_to` are where a true or a false sub expression continues
    /// (the end of the value itself at the top), a comparison jumping to the
    /// true or false label becomes a boolean, and a jump to the start of a
    /// later operand splits the range into the two sides of an and/or. The
    /// operand behind the last unit runs up to `value_end`.
    #[allow(clippy::too_many_arguments)]
    fn parse_value_units(
        &mut self,
        units: &[Unit],
        first: usize,
        last: usize,
        true_to: i32,
        false_to: i32,
        true_label: i32,
        false_label: i32,
        value_end: i32,
    ) -> Result<Expr> {
        if first == last {
            let start = units[last - 1].jmp_pc + 1;
            if start >= value_end {
                return Ok(Expr::make(ExprKind::None, "")); // the comparison itself is the value
            }
            self.run_operands(start, value_end)?;
            // Read before `value_end`: a local declared by the statement
            // starts owning the register right there.
            let dest = self.at(value_end - 1)?.a as i32;
            return self.take_register(dest, value_end - 1);
        }
        // The outermost split: the farthest later operand a jump lands on,
        // the last operand (behind the units) included.
        let trailing_start = units[last - 1].jmp_pc + 1;
        let mut split = last + 1;
        let mut when_true = false;
        for i in first..last {
            for j in (i + 1)..=last {
                let start_of = if j < last {
                    units[j].start
                } else {
                    trailing_start
                };
                if j == last && trailing_start >= value_end {
                    break; // no last operand of its own
                }
                if units[i].target == start_of && (split > last || j > split) {
                    split = j;
                    when_true = self.jumps_when_true(&units[i]);
                }
            }
        }
        if split <= last {
            let at = if split < last {
                units[split].start
            } else {
                trailing_start
            };
            let ln = self.line(units[split - 1].test_pc);
            // `left and right` continues into the right side when true,
            // `left or right` when false.
            let left = if when_true {
                self.parse_value_units(
                    units,
                    first,
                    split,
                    at,
                    false_to,
                    true_label,
                    false_label,
                    at,
                )?
            } else {
                self.parse_value_units(
                    units,
                    first,
                    split,
                    true_to,
                    at,
                    true_label,
                    false_label,
                    at,
                )?
            };
            let right = self.parse_value_units(
                units,
                split,
                last,
                true_to,
                false_to,
                true_label,
                false_label,
                value_end,
            )?;
            return Ok(Self::join(
                if when_true {
                    ExprKind::And
                } else {
                    ExprKind::Or
                },
                left,
                right,
                ln,
            ));
        }
        let u = units[first];
        self.run_operands(u.start, u.test_pc)?;
        let ln = self.line(u.test_pc);
        let in_ = *self.at(u.test_pc)?;
        macro_rules! rest {
            () => {
                self.parse_value_units(
                    units,
                    first + 1,
                    last,
                    true_to,
                    false_to,
                    true_label,
                    false_label,
                    value_end,
                )?
            };
        }
        // A jump to one of the LOADBOOLs makes the test a boolean, whether it
        // is a comparison or a TEST that a not turned into one.
        if u.target == true_label {
            let jump = self.unit_condition(&u, true)?;
            return Ok(Self::join(ExprKind::Or, jump, rest!(), ln));
        }
        if u.target == false_label {
            let pass = self.unit_condition(&u, false)?;
            return Ok(Self::join(ExprKind::And, pass, rest!(), ln));
        }
        if in_.op() == OpCode::Test {
            // The operand itself is the result when the test holds.
            if u.target == (if in_.c != 0 { true_to } else { false_to }) {
                let mut operand = self.take_register(in_.b as i32, u.test_pc)?;
                Self::hint_line(&mut operand, ln);
                return Ok(Self::join(
                    if in_.c != 0 {
                        ExprKind::Or
                    } else {
                        ExprKind::And
                    },
                    operand,
                    rest!(),
                    ln,
                ));
            }
        } else if self.jumps_when_true(&u) && u.target == true_to {
            let jump = self.unit_condition(&u, true)?;
            return Ok(Self::join(ExprKind::Or, jump, rest!(), ln));
        } else if !self.jumps_when_true(&u) && u.target == false_to {
            let pass = self.unit_condition(&u, false)?;
            return Ok(Self::join(ExprKind::And, pass, rest!(), ln));
        }
        bail!(
            "a value jumps into the middle of its operands at pc {}",
            u.jmp_pc
        );
    }

    // --- emission ----------------------------------------------------------

    fn emit(&mut self, body: &[Stmt], return_line: i32) -> String {
        self.depth = 0;
        let close = if body.is_empty() { 0 } else { return_line };
        self.emit_block(body, return_line, close);
        self.w.text()
    }

    fn tok(&mut self, text: &str, ln: i32) {
        self.w.put(text, ln, self.depth);
    }

    /// Emits `e`. `hint` is the line its last token belongs on when the
    /// expression brings no line of its own.
    fn emit_expr(&mut self, e: &Expr, hint: i32) {
        let last = if e.line > 0 { e.line } else { hint };
        match e.kind {
            ExprKind::Nil => self.tok("nil", last),
            ExprKind::True => self.tok("true", last),
            ExprKind::False => self.tok("false", last),
            ExprKind::Number => {
                let text = source_number_text(e.number);
                self.tok(&text, last);
            }
            ExprKind::String => {
                let text = string_literal(&e.text);
                self.tok(&text, last);
            }
            ExprKind::Global | ExprKind::Local => {
                let text = e.text.clone();
                self.tok(&text, last);
            }
            ExprKind::Index => {
                let key = &e.kids[1];
                self.emit_operand(&e.kids[0], K_PRIORITY_ATOM, 0);
                self.w.glue();
                if key.kind == ExprKind::String && is_identifier(&key.text) {
                    self.tok(".", 0);
                    let text = key.text.clone();
                    self.tok(&text, last);
                } else {
                    self.tok("[", 0);
                    self.emit_expr(key, 0);
                    self.tok("]", last);
                }
            }
            ExprKind::Method => {
                let key = &e.kids[1];
                self.emit_operand(&e.kids[0], K_PRIORITY_ATOM, 0);
                self.w.glue();
                self.tok(":", 0);
                let text = if key.kind == ExprKind::String {
                    key.text.clone()
                } else {
                    String::new()
                };
                self.tok(&text, last);
            }
            ExprKind::Call => {
                self.emit_operand(&e.kids[0], K_PRIORITY_ATOM, 0);
                self.w.glue();
                self.tok("(", 0);
                for i in 1..e.kids.len() {
                    if i > 1 {
                        self.tok(",", 0);
                    }
                    self.emit_value(&e.kids[i], i + 1 == e.kids.len(), 0);
                }
                self.tok(")", hint); // CALL is filed under `(`, so only the caller knows the line of `)`
            }
            ExprKind::Binary => {
                // + - * / are left associative: the right operand binds one tighter.
                let priority = priority_of(e);
                self.emit_operand(&e.kids[0], priority, 0);
                let text = e.text.clone();
                self.tok(&text, 0);
                self.emit_operand(&e.kids[1], priority + 1, last);
            }
            ExprKind::Compare => {
                // Comparisons do not chain, so both sides need at least the next level.
                self.emit_operand(&e.kids[0], K_PRIORITY_COMPARE + 1, 0);
                let text = e.text.clone();
                self.tok(&text, 0);
                self.emit_operand(&e.kids[1], K_PRIORITY_COMPARE + 1, last);
            }
            ExprKind::Unary => {
                self.tok("-", 0);
                if e.kids[0].kind != ExprKind::Unary {
                    self.w.glue(); // two minus signs in a row would open a comment
                }
                self.emit_operand(&e.kids[0], K_PRIORITY_UNARY, last);
            }
            ExprKind::Not => {
                self.tok("not", 0);
                self.emit_operand(&e.kids[0], K_PRIORITY_UNARY, last);
            }
            ExprKind::Concat => {
                // One CONCAT instruction covers the whole run; a nested
                // concatenation came from a parenthesised one and has to stay apart.
                for i in 0..e.kids.len() {
                    if i > 0 {
                        self.tok("..", 0);
                    }
                    let hint = if i + 1 == e.kids.len() { last } else { 0 };
                    self.emit_operand(&e.kids[i], K_PRIORITY_CONCAT + 1, hint);
                }
            }
            ExprKind::Table => {
                self.tok("{", 0);
                for i in 0..e.kids.len() {
                    if i > 0 {
                        self.tok(",", 0);
                    }
                    self.emit_value(&e.kids[i], i + 1 == e.kids.len(), 0);
                }
                self.tok("}", last);
            }
            ExprKind::Function => {
                self.tok("(", last);
                self.tok(&e.text, 0);
                self.tok(")", 0);
            }
            ExprKind::And | ExprKind::Or => {
                let priority = priority_of(e);
                self.emit_operand(&e.kids[0], priority, 0);
                self.tok(if e.kind == ExprKind::And { "and" } else { "or" }, 0);
                self.emit_operand(&e.kids[1], priority + 1, hint);
            }
            ExprKind::None => {}
        }
    }

    /// An operand that needs parentheses below `min_priority`.
    fn emit_operand(&mut self, e: &Expr, min_priority: i32, hint: i32) {
        if priority_of(e) < min_priority {
            self.tok("(", 0);
            self.emit_expr(e, 0);
            self.tok(")", hint);
        } else {
            self.emit_expr(e, hint);
        }
    }

    /// A value in a list. The last value of an argument list, a constructor
    /// or a return would hand on every result of a call, so a call that was
    /// cut down to one result there keeps the parentheses that cut it.
    fn emit_value(&mut self, e: &Expr, last: bool, hint: i32) {
        if last && e.kind == ExprKind::Call && !e.multret {
            self.tok("(", 0);
            self.emit_expr(e, 0);
            self.tok(")", hint);
        } else {
            self.emit_expr(e, hint);
        }
    }

    fn emit_list(&mut self, exprs: &[Expr], last_hint: i32, open_last: bool) {
        for (i, e) in exprs.iter().enumerate() {
            if i > 0 {
                self.tok(",", 0);
            }
            let last = i + 1 == exprs.len();
            self.emit_value(e, open_last && last, if last { last_hint } else { 0 });
        }
    }

    /// `next_line` is the line whatever follows the block starts on, or -1.
    /// `close_at` is the line of the instruction that consumed the last token
    /// of the block (the jump out of a then part, the final RETURN of the
    /// chunk) or 0: the text of the block has to reach that line, through the
    /// `end` of its last statement or, failing that, a `;`.
    fn emit_block(&mut self, body: &[Stmt], next_line: i32, close_at: i32) {
        for (i, statement) in body.iter().enumerate() {
            let last = i + 1 == body.len();
            let follow = if last {
                if close_at > 0 { close_at } else { next_line }
            } else {
                body[i + 1].line
            };
            self.emit_statement(statement, follow, last && close_at > 0);
        }
        if !body.is_empty() && close_at > self.w.current() {
            self.tok(";", close_at);
        }
    }

    fn emit_nested(&mut self, body: &[Stmt], next_line: i32, close_at: i32) {
        self.depth += 1;
        self.emit_block(body, next_line, close_at);
        self.depth -= 1;
    }

    /// The line a closing keyword goes on: a line of its own when the next
    /// statement leaves room, else the end of the current line. An exact
    /// request puts it on `next_line` itself whenever that is not behind the
    /// text already: the last `end` of the chunk gives the final RETURN its line.
    fn closing_line(&self, next_line: i32, exact: bool) -> i32 {
        let current = self.w.current();
        if next_line < 0 {
            return current + 1;
        }
        if exact {
            return next_line.max(current);
        }
        if next_line > current + 1 {
            current + 1
        } else {
            current
        }
    }

    fn emit_statement(&mut self, s: &Stmt, next_line: i32, exact_close: bool) {
        match s.kind {
            StmtKind::Call => {
                self.w.advance(s.line);
                self.emit_expr(&s.values[0], 0);
            }
            StmtKind::Assign => {
                self.w.advance(s.line);
                self.emit_list(&s.targets, 0, false);
                self.tok("=", 0);
                self.emit_list(&s.values, s.last_line, false);
            }
            StmtKind::Local => {
                self.w.advance(s.line);
                self.tok("local", 0);
                for (i, name) in s.names.iter().enumerate() {
                    if i > 0 {
                        self.tok(",", 0);
                    }
                    let name = name.clone();
                    self.tok(&name, 0);
                }
                if !s.values.is_empty() {
                    self.tok("=", 0);
                    self.emit_list(&s.values, s.last_line, false);
                }
            }
            StmtKind::Return => {
                self.tok("return", s.line);
                self.emit_list(&s.values, s.last_line, true);
            }
            StmtKind::Break => self.tok("break", s.line),
            StmtKind::If => {
                for i in 0..s.conds.len() {
                    let branch_line = if i == 0 { s.line } else { s.cond_lines[i] };
                    self.tok(if i == 0 { "if" } else { "elseif" }, branch_line);
                    let condition = s.conds[i].clone();
                    self.emit_expr(&condition, 0);
                    self.tok("then", 0);
                    let follow = if i + 1 < s.blocks.len() {
                        Self::branch_start(s, i + 1)
                    } else {
                        next_line
                    };
                    let close = s.close_lines.get(i).copied().unwrap_or(0);
                    let block = s.blocks[i].clone();
                    self.emit_nested(&block, follow, close);
                }
                if s.has_else {
                    let else_part = s.blocks.last().cloned().unwrap_or_default();
                    let follow = else_part.first().map(|st| st.line).unwrap_or(next_line);
                    let line = self.closing_line(follow, false);
                    self.tok("else", line);
                    self.emit_nested(&else_part, next_line, 0);
                }
                let line = self.closing_line(next_line, exact_close);
                self.tok("end", line);
            }
            StmtKind::While => {
                self.tok("while", s.line);
                let condition = s.conds[0].clone();
                self.emit_expr(&condition, 0);
                self.tok("do", 0);
                let block = s.blocks[0].clone();
                self.emit_nested(&block, next_line, 0);
                let line = self.closing_line(next_line, exact_close);
                self.tok("end", line);
            }
            StmtKind::Repeat => {
                self.tok("repeat", s.line);
                let block = s.blocks[0].clone();
                self.emit_nested(&block, s.cond_lines[0], 0);
                self.tok("until", s.cond_lines[0]);
                let condition = s.conds[0].clone();
                self.emit_expr(&condition, s.last_line);
            }
            StmtKind::ForNum => {
                self.tok("for", s.line);
                let name = s.names[0].clone();
                self.tok(&name, 0);
                self.tok("=", 0);
                self.emit_list(&s.values, 0, false);
                self.tok("do", 0);
                let block = s.blocks[0].clone();
                self.emit_nested(&block, next_line, 0);
                let line = self.closing_line(next_line, exact_close);
                self.tok("end", line);
            }
            StmtKind::ForGen => {
                self.tok("for", s.line);
                for (i, name) in s.names.iter().enumerate() {
                    if i > 0 {
                        self.tok(",", 0);
                    }
                    self.tok(name, 0);
                }
                self.tok("in", 0);
                self.emit_list(&s.values, 0, false);
                self.tok("do", 0);
                let block = s.blocks[0].clone();
                self.emit_nested(&block, next_line, 0);
                let line = self.closing_line(next_line, exact_close);
                self.tok("end", line);
            }
        }
    }

    /// The line branch `i` of an `if` starts on: its condition, or for the
    /// else part its first statement (-1 when it is empty).
    fn branch_start(s: &Stmt, i: usize) -> i32 {
        if i < s.conds.len() {
            return s.cond_lines[i];
        }
        s.blocks[i].first().map(|st| st.line).unwrap_or(-1)
    }
}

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
