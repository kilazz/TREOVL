//! The calls a Lua function makes, read off its byte code.
//!
//! A straight pass over the instructions is enough for the scripts of the
//! game, which load their arguments with `LOADK` right in front of the `CALL`,
//! or read a global the script set to a literal at its head
//! (`c = 1 ... SetState("BLOCK_025", c)`). A register written before a jump
//! target that lies between the write and the call is reported as `JOIN`, since
//! another path may have left something else in it. Anything the pass cannot
//! vouch for is reported as dynamic rather than guessed at. This follows
//! TowerHeart's `formats/script/src/call_sites.cpp` (MIT).

use std::collections::HashMap;

use super::model::{
    LuaChunk, LuaFunction, MAX_STACK, OpCode, closure_upvalues, decode_instruction,
};
use super::types::LuaConstant;

/// A is an eight bit field, so a function addresses this many registers.
const REGISTERS: usize = 256;
const JOIN: &str = "JOIN";
const REGISTER: &str = "REGISTER";
/// The origin of a constant read through a global (`c = 1 ... c`).
pub const FOLDED_GLOBAL: &str = "SETGLOBAL";

/// What a register holds when a call reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgKind {
    String,
    Number,
    Boolean,
    Nil,
    /// Anything else: a result, a field, an arithmetic value, an upvalue.
    Dynamic,
}

/// One argument of a call.
#[derive(Debug, Clone, PartialEq)]
pub struct CallArgument {
    pub kind: ArgKind,
    /// String: the constant. Dynamic: the global the register was read from.
    pub text: String,
    pub number: f64,
    pub boolean: bool,
    /// Dynamic: the opcode that last wrote the register, `JOIN` when a jump
    /// target lies between the write and the call, `REGISTER` when nothing
    /// wrote it. A folded constant: `SETGLOBAL`.
    pub origin: String,
    /// A folded constant: the name of the global it was read from.
    pub global: String,
    /// Dynamic, origin `CALL`: the global the call that wrote the register
    /// called, and its first argument when that is a string constant.
    pub call: String,
    pub key: String,
    /// Dynamic, origin `CALL`: the instruction of that call.
    pub call_pc: u32,
}

impl Default for CallArgument {
    fn default() -> Self {
        Self {
            kind: ArgKind::Dynamic,
            text: String::new(),
            number: 0.0,
            boolean: false,
            origin: REGISTER.to_string(),
            global: String::new(),
            call: String::new(),
            key: String::new(),
            call_pc: 0,
        }
    }
}

/// One `CALL` or `TAILCALL` instruction.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CallSite {
    pub pc: u32,
    pub line: i32,
    /// The global the callee register was loaded from; empty when the callee
    /// is not a global.
    pub function: String,
    pub origin: String,
    pub arguments: Vec<CallArgument>,
    /// `B = 0`: the arguments run to the top of the stack; the pass reports
    /// the registers it knows above A.
    pub open_ended: bool,
    pub tail: bool,
}

/// One conditional test: EQ, LT or LE with the two operands RK reads, or TEST
/// with the register it tests in `left`.
#[derive(Debug, Clone, PartialEq)]
pub struct Branch {
    pub pc: u32,
    pub op: OpCode,
    /// EQ, LT and LE: A. TEST: C.
    pub expect: u16,
    pub left: CallArgument,
    pub right: CallArgument,
}

/// The calls and the tests of one function, in code order.
#[derive(Debug, Clone, Default)]
pub struct CallFlow {
    pub calls: Vec<CallSite>,
    pub branches: Vec<Branch>,
}

/// Every call of the function, in code order, then those of its nested
/// functions.
pub fn call_sites(chunk: &LuaChunk) -> Vec<CallSite> {
    let mut writes = HashMap::new();
    count_global_writes(&chunk.main, &mut writes);
    let mut out = Vec::new();
    collect(&chunk.main, &writes, &mut out);
    out
}

/// The calls and the tests of one function.
pub fn call_flow(function: &LuaFunction) -> CallFlow {
    let mut writes = HashMap::new();
    count_global_writes(function, &mut writes);
    let mut flow = CallFlow::default();
    Pass::new(function, &writes).run(&mut flow);
    flow
}

/// SETGLOBAL instructions per global name, over a function and its nested
/// ones.
fn count_global_writes(function: &LuaFunction, writes: &mut HashMap<String, u32>) {
    for word in &function.code {
        let instruction = decode_instruction(*word);
        if instruction.known()
            && instruction.op() == OpCode::SetGlobal
            && let Some(LuaConstant::String(name)) = function.constants.get(instruction.bx as usize)
        {
            *writes.entry(name.clone()).or_insert(0) += 1;
        }
    }
    for child in &function.children {
        count_global_writes(child, writes);
    }
}

fn collect(function: &LuaFunction, writes: &HashMap<String, u32>, out: &mut Vec<CallSite>) {
    let mut flow = CallFlow::default();
    Pass::new(function, writes).run(&mut flow);
    out.extend(flow.calls);
    for child in &function.children {
        collect(child, writes, out);
    }
}

/// What the pass knows about one register.
#[derive(Debug, Clone, Default)]
struct Slot {
    known: bool,
    value: CallArgument,
    set_pc: u32,
    /// A folded global: the SETGLOBAL that wrote the literal it holds.
    folded: bool,
    global_pc: u32,
    /// pc of the GETGLOBAL that wrote this slot (0 if none).
    global_read_pc: u32,
}

/// The literal a global was set to, and where.
struct GlobalLiteral {
    value: CallArgument,
    pc: u32,
}

fn dynamic(origin: &str, name: &str) -> CallArgument {
    CallArgument {
        origin: origin.to_string(),
        text: name.to_string(),
        ..CallArgument::default()
    }
}

/// Running count of the jump targets up to and including each instruction, so
/// "does a target lie in (set, use]" is one subtraction. A target is where a
/// JMP, FORLOOP or TFORPREP lands, and the instruction after the one a test or
/// a LOADBOOL with C set skips.
fn target_counts(function: &LuaFunction) -> Vec<u32> {
    let size = function.code.len();
    let mut target = vec![false; size + 1];
    for (pc, word) in function.code.iter().enumerate() {
        let instruction = decode_instruction(*word);
        if !instruction.known() {
            continue;
        }
        let mut mark = |at: i64| {
            if at >= 0 && at as usize <= size {
                target[at as usize] = true;
            }
        };
        match instruction.op() {
            OpCode::Jmp | OpCode::ForLoop | OpCode::TForPrep => {
                mark(pc as i64 + 1 + i64::from(instruction.sbx));
            }
            OpCode::Eq | OpCode::Lt | OpCode::Le | OpCode::Test | OpCode::TForLoop => {
                mark(pc as i64 + 2);
            }
            OpCode::LoadBool if instruction.c != 0 => mark(pc as i64 + 2),
            _ => {}
        }
    }
    let mut counts = vec![0u32; size + 1];
    let mut running = 0;
    for (pc, count) in counts.iter_mut().enumerate() {
        running += u32::from(target[pc]);
        *count = running;
    }
    counts
}

struct Pass<'a> {
    function: &'a LuaFunction,
    writes: &'a HashMap<String, u32>,
    targets: Vec<u32>,
    slots: Vec<Slot>,
    literals: HashMap<String, GlobalLiteral>,
    rewritten: std::collections::HashSet<String>,
    written: std::collections::HashSet<String>,
    value_reads: Vec<(String, u32)>,
    callee_reads: std::collections::HashSet<u32>,
}

impl<'a> Pass<'a> {
    fn new(function: &'a LuaFunction, writes: &'a HashMap<String, u32>) -> Self {
        Self {
            function,
            writes,
            targets: target_counts(function),
            slots: vec![Slot::default(); REGISTERS],
            literals: HashMap::new(),
            rewritten: std::collections::HashSet::new(),
            written: std::collections::HashSet::new(),
            value_reads: Vec::new(),
            callee_reads: std::collections::HashSet::new(),
        }
    }

    fn run(&mut self, out: &mut CallFlow) {
        let mut pc = 0usize;
        while pc < self.function.code.len() {
            let instruction = decode_instruction(self.function.code[pc]);
            if !instruction.known() {
                self.write(instruction.a as usize, dynamic("UNKNOWN", ""), pc as u32);
                pc += 1;
                continue;
            }
            self.branch(&instruction, pc as u32, &mut out.branches);
            let upvalues = self.step(&instruction, pc as u32, &mut out.calls);
            pc += 1 + upvalues;
        }
    }

    /// The value of a register as the instruction at `pc` reads it: unknown
    /// when nothing wrote it, a join when a jump target lies between the write
    /// and the read.
    fn read(&self, reg: usize, pc: u32) -> CallArgument {
        let Some(slot) = self.slots.get(reg).filter(|slot| slot.known) else {
            return dynamic(REGISTER, "");
        };
        if slot.set_pc < pc && self.targets[pc as usize] - self.targets[slot.set_pc as usize] != 0 {
            return dynamic(JOIN, "");
        }
        if slot.folded && self.targets[pc as usize] - self.targets[slot.global_pc as usize] != 0 {
            // another path may reach the read with the global unset
            return dynamic("GETGLOBAL", &slot.value.global);
        }
        slot.value.clone()
    }

    fn write(&mut self, reg: usize, value: CallArgument, pc: u32) {
        let Some(slot) = self.slots.get_mut(reg) else {
            return;
        };
        *slot = Slot {
            known: true,
            value,
            set_pc: pc,
            folded: false,
            global_pc: 0,
            global_read_pc: 0,
        };
    }

    /// An RK operand: a constant from `MAX_STACK` on, a register below it.
    fn rk(&self, operand: u16, pc: u32) -> CallArgument {
        if operand >= MAX_STACK {
            self.constant(operand - MAX_STACK)
        } else {
            self.read(operand as usize, pc)
        }
    }

    fn constant(&self, index: u16) -> CallArgument {
        // A constant has no origin: it was loaded, not read through a name.
        let mut value = match self.function.constants.get(index as usize) {
            Some(LuaConstant::String(text)) => CallArgument {
                kind: ArgKind::String,
                text: text.clone(),
                ..CallArgument::default()
            },
            Some(LuaConstant::Number(number)) => CallArgument {
                kind: ArgKind::Number,
                number: *number,
                ..CallArgument::default()
            },
            Some(LuaConstant::Bool(flag)) => CallArgument {
                kind: ArgKind::Boolean,
                boolean: *flag,
                ..CallArgument::default()
            },
            Some(LuaConstant::Nil) => CallArgument {
                kind: ArgKind::Nil,
                ..CallArgument::default()
            },
            None => return dynamic("LOADK", ""),
        };
        value.origin.clear();
        value
    }

    /// EQ, LT, LE and TEST, with what their operands hold.
    fn branch(&self, instruction: &super::model::Instruction, pc: u32, out: &mut Vec<Branch>) {
        match instruction.op() {
            OpCode::Eq | OpCode::Lt | OpCode::Le => out.push(Branch {
                pc,
                op: instruction.op(),
                expect: instruction.a as u16,
                left: self.rk(instruction.b, pc),
                right: self.rk(instruction.c, pc),
            }),
            OpCode::Test => out.push(Branch {
                pc,
                op: OpCode::Test,
                expect: instruction.c,
                left: self.read(instruction.b as usize, pc),
                right: CallArgument::default(),
            }),
            _ => {}
        }
    }

    fn global_name(&self, index: u32) -> String {
        match self.function.constants.get(index as usize) {
            Some(LuaConstant::String(name)) => name.clone(),
            _ => String::new(),
        }
    }

    /// GETGLOBAL: the literal of the only write of the global when that write
    /// came first, else the read itself.
    fn get_global(&mut self, instruction: &super::model::Instruction, pc: u32) {
        let name = self.global_name(instruction.bx);
        if !name.is_empty() {
            self.value_reads.push((name.clone(), pc));
        }
        let Some(literal) = self.literals.get(&name) else {
            self.write(instruction.a as usize, dynamic("GETGLOBAL", &name), pc);
            if let Some(slot) = self.slots.get_mut(instruction.a as usize) {
                slot.global_read_pc = pc;
            }
            return;
        };
        let mut value = literal.value.clone();
        value.origin = FOLDED_GLOBAL.to_string();
        value.global = name;
        let global_pc = literal.pc;
        self.write(instruction.a as usize, value, pc);
        if let Some(slot) = self.slots.get_mut(instruction.a as usize) {
            slot.folded = true;
            slot.global_pc = global_pc;
            slot.global_read_pc = pc;
        }
    }

    /// SETGLOBAL: a literal the chunk writes to that global and nothing else;
    /// a global given anything but a function the chunk makes is noted.
    fn set_global(&mut self, instruction: &super::model::Instruction, pc: u32) {
        let name = self.global_name(instruction.bx);
        if name.is_empty() {
            return;
        }
        self.written.insert(name.clone());
        let value = self.read(instruction.a as usize, pc);
        if value.origin != "CLOSURE" {
            self.rewritten.insert(name.clone());
        }
        if self.writes.get(&name).copied() != Some(1) {
            return;
        }
        if value.kind != ArgKind::Dynamic && value.origin.is_empty() {
            self.literals.insert(name, GlobalLiteral { value, pc });
        }
    }

    fn forget(&mut self, from: usize) {
        for slot in self.slots.iter_mut().skip(from) {
            slot.known = false;
        }
    }

    /// Runs one instruction; returns how many upvalue-naming instructions
    /// follow a CLOSURE.
    fn step(
        &mut self,
        instruction: &super::model::Instruction,
        pc: u32,
        out: &mut Vec<CallSite>,
    ) -> usize {
        let a = instruction.a as usize;
        match instruction.op() {
            OpCode::Move => {
                let value = self.read(instruction.b as usize, pc);
                self.write(a, value, pc);
            }
            OpCode::LoadK => {
                let value = self.constant(instruction.bx as u16);
                self.write(a, value, pc);
            }
            OpCode::LoadBool => self.write(
                a,
                CallArgument {
                    kind: ArgKind::Boolean,
                    boolean: instruction.b != 0,
                    ..CallArgument::default()
                },
                pc,
            ),
            OpCode::LoadNil => {
                for reg in a..=a + instruction.b as usize {
                    self.write(
                        reg,
                        CallArgument {
                            kind: ArgKind::Nil,
                            ..CallArgument::default()
                        },
                        pc,
                    );
                }
            }
            OpCode::GetGlobal => self.get_global(instruction, pc),
            OpCode::SetGlobal => self.set_global(instruction, pc),
            OpCode::Self_ => {
                // R(A+1) := R(B); R(A) := R(B)[RK(C)]
                let object = self.read(instruction.b as usize, pc);
                self.write(a + 1, object, pc);
                self.write(a, dynamic("SELF", ""), pc);
            }
            OpCode::Test => {
                // R(A) := R(B) on one path only, so the register is uncertain
                // afterwards unless it is its own source
                if instruction.a != instruction.b as u8 {
                    self.write(a, dynamic("TEST", ""), pc);
                }
            }
            OpCode::Call | OpCode::TailCall => self.call(instruction, pc, out),
            OpCode::Return => self.forget(0),
            OpCode::ForLoop => self.write(a, dynamic("FORLOOP", ""), pc),
            OpCode::TForLoop => {
                for reg in a + 2..=a + 2 + instruction.c as usize {
                    self.write(reg, dynamic("TFORLOOP", ""), pc);
                }
            }
            OpCode::TForPrep => {
                self.write(a, dynamic("TFORPREP", ""), pc);
                self.write(a + 1, dynamic("TFORPREP", ""), pc);
            }
            OpCode::SetUpval
            | OpCode::SetTable
            | OpCode::SetList
            | OpCode::SetListO
            | OpCode::Close
            | OpCode::Jmp
            | OpCode::Eq
            | OpCode::Lt
            | OpCode::Le => {}
            OpCode::GetUpval
            | OpCode::GetTable
            | OpCode::NewTable
            | OpCode::Add
            | OpCode::Sub
            | OpCode::Mul
            | OpCode::Div
            | OpCode::Pow
            | OpCode::Unm
            | OpCode::Not
            | OpCode::Concat
            | OpCode::Closure => {
                let name = instruction.name().to_string();
                self.write(a, dynamic(&name, ""), pc);
            }
        }
        if instruction.op() == OpCode::Closure {
            closure_upvalues(self.function, instruction)
        } else {
            0
        }
    }

    fn call(&mut self, instruction: &super::model::Instruction, pc: u32, out: &mut Vec<CallSite>) {
        let a = instruction.a as usize;
        let callee = self.read(a, pc);
        let mut site = CallSite {
            pc,
            line: self
                .function
                .line_info
                .get(pc as usize)
                .copied()
                .unwrap_or(0),
            function: if callee.kind == ArgKind::Dynamic && callee.origin == "GETGLOBAL" {
                callee.text.clone()
            } else {
                String::new()
            },
            origin: if callee.kind == ArgKind::Dynamic || !callee.origin.is_empty() {
                callee.origin.clone()
            } else {
                "LOADK".to_string()
            },
            open_ended: instruction.b == 0,
            tail: instruction.op() == OpCode::TailCall,
            arguments: Vec::new(),
        };
        if instruction.b != 0 {
            for index in 1..instruction.b as usize {
                site.arguments.push(self.read(a + index, pc));
            }
        } else {
            // the arguments run to the top of the stack; the registers the
            // pass knows above A are the ones it can name
            let mut reg = a + 1;
            while reg < REGISTERS && self.slots[reg].known {
                site.arguments.push(self.read(reg, pc));
                reg += 1;
            }
        }
        // the first result says which call gave it: GetMetaInt("Buy_Spire")
        let mut result = dynamic("CALL", "");
        result.call = site.function.clone();
        result.call_pc = pc;
        if let Some(first) = site
            .arguments
            .first()
            .filter(|arg| arg.kind == ArgKind::String)
        {
            result.key = first.text.clone();
        }
        if let Some(slot) = self.slots.get(a)
            && slot.global_read_pc != 0
        {
            self.callee_reads.insert(slot.global_read_pc);
        }
        out.push(site);
        // the results land in R(A) upwards and everything above them is free
        self.forget(a);
        let results = instruction.c as usize;
        if results == 0 || results > 1 {
            self.write(a, result, pc);
        }
        for index in 1..results.saturating_sub(1) {
            self.write(a + index, dynamic("CALL", ""), pc);
        }
    }
}

/// The argument as source text: `"C_GATE"`, `0.5`, `true`, `nil`, the name of
/// a global it was read from, `<JOIN>` for a value a branch may have changed,
/// or `?` for anything else dynamic.
pub fn argument_text(argument: &CallArgument) -> String {
    match argument.kind {
        ArgKind::String => format!("{:?}", argument.text),
        ArgKind::Number => format!("{}", argument.number),
        ArgKind::Boolean => argument.boolean.to_string(),
        ArgKind::Nil => "nil".to_string(),
        ArgKind::Dynamic => {
            if argument.origin == "GETGLOBAL" && !argument.text.is_empty() {
                argument.text.clone()
            } else if argument.origin == "CALL" && !argument.call.is_empty() {
                format!("{}()", argument.call)
            } else if argument.origin == JOIN {
                "<JOIN>".to_string()
            } else {
                "?".to_string()
            }
        }
    }
}

/// The call as one line of source.
pub fn call_text(site: &CallSite) -> String {
    let arguments: Vec<String> = site.arguments.iter().map(argument_text).collect();
    let mut text = if site.function.is_empty() {
        "<field>".to_string()
    } else {
        site.function.clone()
    };
    text.push('(');
    text.push_str(&arguments.join(", "));
    if site.open_ended {
        if site.arguments.is_empty() {
            text.push_str("...");
        } else {
            text.push_str(", ...");
        }
    }
    text.push(')');
    if site.tail {
        text.push_str(" [tail]");
    }
    text
}

/// The globals a function and its nested ones write (SETGLOBAL) with anything
/// but a function they make (CLOSURE).
pub fn rewritten_globals(function: &LuaFunction) -> std::collections::HashSet<String> {
    let mut writes = std::collections::HashMap::new();
    count_global_writes(function, &mut writes);
    let mut out = std::collections::HashSet::new();
    collect_rewritten(function, &writes, &mut out);
    out
}

/// Every global a function and its nested ones write (SETGLOBAL), whatever
/// the value.
pub fn written_globals(function: &LuaFunction) -> std::collections::HashSet<String> {
    let mut writes = std::collections::HashMap::new();
    count_global_writes(function, &mut writes);
    let mut out = std::collections::HashSet::new();
    collect_written(function, &writes, &mut out);
    out
}

/// Where a function and its nested ones read the global `name` as a value
/// rather than to call it there: source lines in code order.
pub fn global_value_reads(function: &LuaFunction, name: &str) -> Vec<i32> {
    let mut writes = std::collections::HashMap::new();
    count_global_writes(function, &mut writes);
    let mut out = Vec::new();
    collect_value_reads(function, &writes, name, &mut out);
    out
}

fn collect_rewritten(
    function: &LuaFunction,
    writes: &std::collections::HashMap<String, u32>,
    out: &mut std::collections::HashSet<String>,
) {
    let mut pass = Pass::new(function, writes);
    let mut flow = CallFlow::default();
    pass.run(&mut flow);
    let r = std::mem::take(&mut pass.rewritten);
    out.extend(r);
    for child in &function.children {
        collect_rewritten(child, writes, out);
    }
}

fn collect_written(
    function: &LuaFunction,
    writes: &std::collections::HashMap<String, u32>,
    out: &mut std::collections::HashSet<String>,
) {
    let mut pass = Pass::new(function, writes);
    let mut flow = CallFlow::default();
    pass.run(&mut flow);
    let w = std::mem::take(&mut pass.written);
    out.extend(w);
    for child in &function.children {
        collect_written(child, writes, out);
    }
}

fn collect_value_reads(
    function: &LuaFunction,
    writes: &std::collections::HashMap<String, u32>,
    name: &str,
    out: &mut Vec<i32>,
) {
    let mut pass = Pass::new(function, writes);
    let mut flow = CallFlow::default();
    pass.run(&mut flow);
    let vr = std::mem::take(&mut pass.value_reads);
    let cr = pass.callee_reads.clone();
    for (g, pc) in &vr {
        if g == name && !cr.contains(pc) {
            let line = function.line_info.get(*pc as usize).copied().unwrap_or(0);
            out.push(line);
        }
    }
    for child in &function.children {
        collect_value_reads(child, writes, name, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::assets::logic::lua::model::MAX_ARG_SBX;

    fn site(function: &str, arguments: Vec<CallArgument>) -> CallSite {
        CallSite {
            pc: 0,
            line: 3,
            function: function.to_string(),
            origin: "GETGLOBAL".to_string(),
            arguments,
            open_ended: false,
            tail: false,
        }
    }

    fn string(value: &str) -> CallArgument {
        CallArgument {
            kind: ArgKind::String,
            text: value.to_string(),
            ..CallArgument::default()
        }
    }

    fn number(value: f64) -> CallArgument {
        CallArgument {
            kind: ArgKind::Number,
            number: value,
            ..CallArgument::default()
        }
    }

    fn i_abc(op: OpCode, a: u32, b: u32, c: u32) -> u32 {
        (op as u32) | (c << 6) | (b << 15) | (a << 24)
    }

    fn i_abx(op: OpCode, a: u32, bx: u32) -> u32 {
        (op as u32) | (bx << 6) | (a << 24)
    }

    fn i_asbx(op: OpCode, a: u32, sbx: i32) -> u32 {
        i_abx(op, a, (sbx + MAX_ARG_SBX) as u32)
    }

    fn function_of(constants: Vec<LuaConstant>, code: Vec<u32>) -> LuaFunction {
        LuaFunction {
            max_stack: 8,
            constants,
            code,
            ..LuaFunction::default()
        }
    }

    #[test]
    fn call_text_spells_literals_globals_and_dynamic_values() {
        let global = CallArgument {
            origin: "GETGLOBAL".to_string(),
            text: "GetMetaInt".to_string(),
            ..CallArgument::default()
        };
        let call = CallArgument {
            origin: "CALL".to_string(),
            call: "GetMetaInt".to_string(),
            ..CallArgument::default()
        };
        let text = call_text(&site(
            "SetState",
            vec![string("BLOCK_010"), call, global, number(0.5)],
        ));
        assert_eq!(
            text,
            "SetState(\"BLOCK_010\", GetMetaInt(), GetMetaInt, 0.5)"
        );
    }

    #[test]
    fn open_ended_calls_end_in_ellipsis() {
        let mut site = site("print", vec![string("hello")]);
        site.open_ended = true;
        assert_eq!(call_text(&site), "print(\"hello\", ...)");
    }

    #[test]
    fn a_register_written_on_one_branch_is_a_join() {
        // local a = "A"; if Flag then a = "B" end; F(a)
        let function = function_of(
            vec![
                LuaConstant::String("A".to_string()),
                LuaConstant::String("Flag".to_string()),
                LuaConstant::String("B".to_string()),
                LuaConstant::String("F".to_string()),
            ],
            vec![
                i_abx(OpCode::LoadK, 0, 0),
                i_abx(OpCode::GetGlobal, 1, 1),
                i_abc(OpCode::Test, 1, 1, 0),
                i_asbx(OpCode::Jmp, 0, 1),
                i_abx(OpCode::LoadK, 0, 2),
                i_abx(OpCode::GetGlobal, 1, 3),
                i_abc(OpCode::Move, 2, 0, 0),
                i_abc(OpCode::Call, 1, 2, 1),
                i_abc(OpCode::Return, 0, 1, 0),
            ],
        );
        let flow = call_flow(&function);
        assert_eq!(flow.calls.len(), 1);
        assert_eq!(flow.calls[0].arguments.len(), 1);
        assert_eq!(flow.calls[0].arguments[0].kind, ArgKind::Dynamic);
        assert_eq!(flow.calls[0].arguments[0].origin, JOIN);
        assert_eq!(call_text(&flow.calls[0]), "F(<JOIN>)");
    }

    #[test]
    fn a_global_holding_a_literal_is_folded() {
        // c = 1; SetState("BLOCK_025", c)
        let function = function_of(
            vec![
                LuaConstant::String("c".to_string()),
                LuaConstant::Number(1.0),
                LuaConstant::String("SetState".to_string()),
                LuaConstant::String("BLOCK_025".to_string()),
            ],
            vec![
                i_abx(OpCode::LoadK, 0, 1),
                i_abx(OpCode::SetGlobal, 0, 0),
                i_abx(OpCode::GetGlobal, 1, 2),
                i_abx(OpCode::LoadK, 2, 3),
                i_abx(OpCode::GetGlobal, 3, 0),
                i_abc(OpCode::Call, 1, 3, 1),
                i_abc(OpCode::Return, 0, 1, 0),
            ],
        );
        let flow = call_flow(&function);
        assert_eq!(flow.calls.len(), 1);
        let argument = &flow.calls[0].arguments[1];
        assert_eq!(argument.kind, ArgKind::Number);
        assert_eq!(argument.number, 1.0);
        assert_eq!(argument.origin, FOLDED_GLOBAL);
        assert_eq!(argument.global, "c");
        assert_eq!(call_text(&flow.calls[0]), "SetState(\"BLOCK_025\", 1)");
    }

    #[test]
    fn a_folded_global_read_after_a_jump_target_stays_a_global() {
        // c = 1; if Test then X = "BLOCK_025" end; SetState(X, c)
        let function = function_of(
            vec![
                LuaConstant::String("c".to_string()),
                LuaConstant::Number(1.0),
                LuaConstant::String("SetState".to_string()),
                LuaConstant::String("BLOCK_025".to_string()),
            ],
            vec![
                i_abx(OpCode::LoadK, 0, 1),
                i_abx(OpCode::SetGlobal, 0, 0),
                i_abc(OpCode::Test, 5, 5, 0),
                i_asbx(OpCode::Jmp, 0, 1),
                i_abx(OpCode::LoadK, 1, 3),
                i_abx(OpCode::GetGlobal, 2, 2),
                i_abx(OpCode::LoadK, 3, 3),
                i_abx(OpCode::GetGlobal, 4, 0),
                i_abc(OpCode::Call, 2, 3, 1),
                i_abc(OpCode::Return, 0, 1, 0),
            ],
        );
        let flow = call_flow(&function);
        assert_eq!(flow.calls.len(), 1);
        assert_eq!(flow.calls[0].arguments.len(), 2);
        let argument = &flow.calls[0].arguments[1];
        assert_eq!(argument.kind, ArgKind::Dynamic);
        assert_eq!(argument.origin, "GETGLOBAL");
        assert_eq!(argument.text, "c");
        assert_eq!(call_text(&flow.calls[0]), "SetState(\"BLOCK_025\", c)");
    }

    #[test]
    fn the_calls_of_a_compiler_built_chunk_read_their_arguments() {
        // The shipped scripts are compiled, so the pass is checked on code a
        // compiler laid out: the call sites carry the literal arguments.
        let path = treovl_base::data::test_game_root().join("Resources/System_Quests.spf");
        let Ok(data) = std::fs::read(path) else {
            return;
        };
        let archive = crate::engine::assets::spf::parse_spf(&data).expect("parse quest archive");
        let mut scripts = 0usize;
        let mut calls = 0usize;
        let mut folded = 0usize;
        let mut sample: Vec<String> = Vec::new();
        for quest in &archive.quests {
            for script in quest.scripts.values() {
                let Ok(chunk) = super::super::model::parse_lua_chunk(&script.bytecode) else {
                    continue;
                };
                scripts += 1;
                let found = call_sites(&chunk);
                calls += found.len();
                folded += found
                    .iter()
                    .flat_map(|call| &call.arguments)
                    .filter(|argument| argument.origin == FOLDED_GLOBAL)
                    .count();
                if sample.len() < 3 {
                    sample.extend(found.iter().map(call_text));
                }
            }
        }
        println!(
            "{scripts} scripts, {calls} calls, {folded} folded arguments, e.g. {:?}",
            &sample[..sample.len().min(3)]
        );
        assert!(scripts > 10, "only {scripts} scripts parsed");
        assert!(calls > 50, "only {calls} calls found");
    }

    #[test]
    fn a_call_of_a_non_global_is_written_as_a_field() {
        let mut site = site("", vec![]);
        site.origin = "GETTABLE".to_string();
        assert_eq!(call_text(&site), "<field>()");
    }

    #[test]
    fn an_open_ended_call_names_the_registers_it_knows() {
        // Print(GetAlias()) with the results of the inner call running to the top
        let function = function_of(
            vec![
                LuaConstant::String("Print".to_string()),
                LuaConstant::String("GetAlias".to_string()),
            ],
            vec![
                i_abx(OpCode::GetGlobal, 0, 0),
                i_abx(OpCode::GetGlobal, 1, 1),
                i_abc(OpCode::Call, 1, 1, 0),
                i_abc(OpCode::Call, 0, 0, 1),
                i_abc(OpCode::Return, 0, 1, 0),
            ],
        );
        let flow = call_flow(&function);
        assert_eq!(flow.calls.len(), 2);
        assert!(flow.calls[1].open_ended);
        assert_eq!(flow.calls[1].arguments.len(), 1);
        assert_eq!(flow.calls[1].arguments[0].origin, "CALL");
        assert_eq!(call_text(&flow.calls[1]), "Print(GetAlias(), ...)");
    }
}
