//! The calls a Lua function makes, read off its byte code.
//!
//! A straight pass over the instructions is enough for the scripts of the
//! game, which load their arguments with `LOADK` right in front of the `CALL`.
//! Anything the pass cannot vouch for is reported as dynamic rather than
//! guessed at. This follows TowerHeart's `formats/script/src/call_sites.cpp`
//! (MIT), without its folding of globals that hold a literal: an argument read
//! through a global is reported by that global's name.

use super::model::{LuaChunk, LuaFunction, decode_instruction};
use super::types::LuaConstant;

const OP_MOVE: u8 = 0;
const OP_LOADK: u8 = 1;
const OP_LOADBOOL: u8 = 2;
const OP_LOADNIL: u8 = 3;
const OP_GETUPVAL: u8 = 4;
const OP_GETGLOBAL: u8 = 5;
const OP_CALL: u8 = 25;
const OP_TAILCALL: u8 = 26;
const OP_RETURN: u8 = 27;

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
    /// Dynamic: the opcode that last wrote the register, or `REGISTER`.
    pub origin: String,
    /// Dynamic, origin `CALL`: the global the call that wrote the register
    /// called, and its first argument when that is a string constant.
    pub call: String,
    pub key: String,
}

impl Default for CallArgument {
    fn default() -> Self {
        Self {
            kind: ArgKind::Dynamic,
            text: String::new(),
            number: 0.0,
            boolean: false,
            origin: "REGISTER".to_string(),
            call: String::new(),
            key: String::new(),
        }
    }
}

/// One `CALL` or `TAILCALL` instruction.
#[derive(Debug, Clone, PartialEq)]
pub struct CallSite {
    pub pc: u32,
    pub line: i32,
    /// The global the callee register was loaded from; empty when the callee
    /// is not a global.
    pub function: String,
    pub origin: String,
    pub arguments: Vec<CallArgument>,
    /// `B = 0`: the arguments run to the top of the stack.
    pub open_ended: bool,
    pub tail: bool,
}

/// Every call of the function, in code order, then those of its nested
/// functions.
pub fn call_sites(chunk: &LuaChunk) -> Vec<CallSite> {
    let mut out = Vec::new();
    collect(&chunk.main, &mut out);
    out
}

fn collect(function: &LuaFunction, out: &mut Vec<CallSite>) {
    let mut registers: Vec<CallArgument> = Vec::new();
    // Highest register written since the last call: `B = 0` reads the
    // arguments from A+1 up to the top of the stack, which is what this is.
    let mut written_top = 0usize;
    let mut pc = 0usize;
    while pc < function.code.len() {
        let instruction = decode_instruction(function.code[pc]);
        let a = instruction.a as usize;
        let op = instruction.opcode;

        match op {
            OP_MOVE => {
                let value = registers
                    .get(instruction.b as usize)
                    .cloned()
                    .unwrap_or_default();
                set(&mut registers, a, value);
                written_top = written_top.max(a + 1);
            }
            OP_LOADK => {
                let argument = match function.constants.get(instruction.bx as usize) {
                    Some(LuaConstant::String(text)) => CallArgument {
                        kind: ArgKind::String,
                        text: text.clone(),
                        origin: "LOADK".to_string(),
                        ..CallArgument::default()
                    },
                    Some(LuaConstant::Number(number)) => CallArgument {
                        kind: ArgKind::Number,
                        number: *number,
                        origin: "LOADK".to_string(),
                        ..CallArgument::default()
                    },
                    Some(LuaConstant::Bool(value)) => CallArgument {
                        kind: ArgKind::Boolean,
                        boolean: *value,
                        origin: "LOADK".to_string(),
                        ..CallArgument::default()
                    },
                    Some(LuaConstant::Nil) => CallArgument {
                        kind: ArgKind::Nil,
                        origin: "LOADK".to_string(),
                        ..CallArgument::default()
                    },
                    None => CallArgument::default(),
                };
                set(&mut registers, a, argument);
                written_top = written_top.max(a + 1);
            }
            OP_LOADBOOL => {
                set(
                    &mut registers,
                    a,
                    CallArgument {
                        kind: ArgKind::Boolean,
                        boolean: instruction.b != 0,
                        origin: "LOADBOOL".to_string(),
                        ..CallArgument::default()
                    },
                );
                written_top = written_top.max(a + 1);
            }
            OP_LOADNIL => {
                for register in a..=a + instruction.b as usize {
                    set(
                        &mut registers,
                        register,
                        CallArgument {
                            kind: ArgKind::Nil,
                            origin: "LOADNIL".to_string(),
                            ..CallArgument::default()
                        },
                    );
                    written_top = written_top.max(register + 1);
                }
            }
            OP_GETGLOBAL => {
                let name = match function.constants.get(instruction.bx as usize) {
                    Some(LuaConstant::String(name)) => name.clone(),
                    _ => String::new(),
                };
                set(
                    &mut registers,
                    a,
                    CallArgument {
                        text: name,
                        origin: "GETGLOBAL".to_string(),
                        ..CallArgument::default()
                    },
                );
                written_top = written_top.max(a + 1);
            }
            OP_GETUPVAL => {
                set(
                    &mut registers,
                    a,
                    CallArgument {
                        origin: "GETUPVAL".to_string(),
                        ..CallArgument::default()
                    },
                );
                written_top = written_top.max(a + 1);
            }
            OP_CALL | OP_TAILCALL => {
                let tail = op == OP_TAILCALL;
                let callee = registers.get(a).cloned().unwrap_or_default();
                let global = callee.origin == "GETGLOBAL";
                let first = registers.get(a + 1).cloned().unwrap_or_default();
                let mut site = CallSite {
                    pc: pc as u32,
                    line: function.line_info.get(pc).copied().unwrap_or(0),
                    function: if global { callee.text.clone() } else { String::new() },
                    origin: callee.origin.clone(),
                    arguments: Vec::new(),
                    open_ended: instruction.b == 0,
                    tail,
                };
                let count = if instruction.b == 0 {
                    written_top.saturating_sub(a + 1)
                } else {
                    (instruction.b as usize).saturating_sub(1)
                };
                for index in 0..count {
                    site.arguments
                        .push(registers.get(a + 1 + index).cloned().unwrap_or_default());
                }
                out.push(site);
                let mut result = CallArgument {
                    origin: "CALL".to_string(),
                    ..CallArgument::default()
                };
                if global {
                    result.call = callee.text;
                }
                if first.kind == ArgKind::String {
                    result.key = first.text;
                }
                set(&mut registers, a, result);
                // The results occupy A..A+C-1; an open end leaves only A.
                written_top = if instruction.c == 0 {
                    a + 1
                } else {
                    a + instruction.c as usize
                };
            }
            OP_RETURN => break,
            _ => {}
        }
        pc += 1;
    }

    for child in &function.children {
        collect(child, out);
    }
}

fn set(registers: &mut Vec<CallArgument>, register: usize, value: CallArgument) {
    if registers.len() <= register {
        registers.resize(register + 1, CallArgument::default());
    }
    registers[register] = value;
}

/// The argument as source text: `"C_GATE"`, `0.5`, `true`, `nil`, the name of
/// a global it was read from, or `?` for anything else dynamic.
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
    if site.open_ended && !site.arguments.is_empty() {
        text.push_str(", ...");
    }
    text.push(')');
    if site.tail {
        text.push_str(" [tail]");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn shipped_quest_scripts_have_call_sites() {
        let path = treovl_base::data::test_game_root().join("Resources/System_Quests.spf");
        let Ok(data) = std::fs::read(path) else {
            return;
        };
        let archive = crate::engine::assets::spf::parse_spf(&data).expect("parse quest archive");
        let mut scripts = 0usize;
        let mut calls = 0usize;
        let mut sample: Vec<String> = Vec::new();
        for quest in &archive.quests {
            for script in quest.scripts.values() {
                let Ok(chunk) = super::super::model::parse_lua_chunk(&script.bytecode) else {
                    continue;
                };
                scripts += 1;
                let found = call_sites(&chunk);
                calls += found.len();
                if sample.len() < 3 {
                    sample.extend(found.iter().map(call_text));
                }
            }
        }
        println!("{scripts} scripts, {calls} calls, e.g. {:?}", &sample[..sample.len().min(3)]);
        assert!(scripts > 10, "only {scripts} scripts parsed");
        assert!(calls > 50, "only {calls} calls found");
    }

    #[test]
    fn a_call_of_a_non_global_is_written_as_a_field() {
        let mut site = site("", vec![]);
        site.origin = "GETTABLE".to_string();
        assert_eq!(call_text(&site), "<field>()");
    }
}
