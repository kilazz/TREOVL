//! Which instructions of a function run, read off its byte code alone.
//!
//! A test whose operands are constants takes one way, every other test takes
//! both. No script is run. This follows TowerHeart's
//! `formats/script/src/reach.cpp` (MIT).

use std::collections::HashMap;

use super::call_sites::{ArgKind, Branch, CallArgument};
use super::model::{Instruction, LuaFunction, OpCode, closure_upvalues, decode_instruction};

/// Whether an instruction runs when its function does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// No path the decided tests leave reaches it.
    Never,
    /// A path reaches it and another passes it by.
    Maybe,
    /// Every path from the start to an end passes it.
    Always,
}

/// What a call answers where it is known, as a constant, or none.
pub type CallValue<'a> = &'a dyn Fn(&CallArgument) -> Option<CallArgument>;

/// A value a test compares, where it is known.
struct Known {
    kind: ArgKind,
    number: f64,
    text: String,
    boolean: bool,
}

fn known_value(argument: &CallArgument, value: CallValue<'_>) -> Option<Known> {
    if argument.kind == ArgKind::Dynamic {
        let answer = value(argument)?;
        if answer.kind == ArgKind::Dynamic {
            return None;
        }
        return Some(Known {
            kind: answer.kind,
            number: answer.number,
            text: answer.text,
            boolean: answer.boolean,
        });
    }
    Some(Known {
        kind: argument.kind,
        number: argument.number,
        text: argument.text.clone(),
        boolean: argument.boolean,
    })
}

/// Lua: nil and false are false, every other value true.
fn truthy(known: &Known) -> bool {
    if known.kind == ArgKind::Boolean {
        known.boolean
    } else {
        known.kind != ArgKind::Nil
    }
}

/// What the test of an EQ, LT or LE gives, where its operands are known.
fn compared(branch: &Branch, left: &Known, right: &Known) -> Option<bool> {
    if branch.op == OpCode::Eq {
        if left.kind != right.kind {
            return Some(false);
        }
        return Some(match left.kind {
            ArgKind::Number => left.number == right.number,
            ArgKind::String => left.text == right.text,
            ArgKind::Boolean => left.boolean == right.boolean,
            _ => true, // nil and nil
        });
    }
    if left.kind != ArgKind::Number || right.kind != ArgKind::Number {
        return None;
    }
    Some(if branch.op == OpCode::Lt {
        left.number < right.number
    } else {
        left.number <= right.number
    })
}

/// Whether the test skips the jump behind it: EQ, LT and LE skip it when their
/// result is not A, TEST when the falseness of its register is C. None where
/// the operands are not known.
fn skips(branch: &Branch, value: CallValue<'_>) -> Option<bool> {
    let left = known_value(&branch.left, value)?;
    if branch.op == OpCode::Test {
        return Some(u16::from(!truthy(&left)) == branch.expect);
    }
    let right = known_value(&branch.right, value)?;
    let result = compared(branch, &left, &right)?;
    Some(u16::from(result) != branch.expect)
}

/// The instructions each one may pass to; the size of the code stands for the
/// end.
struct Paths {
    size: u32,
    next: Vec<Vec<u32>>,
}

impl Paths {
    fn new(function: &LuaFunction, branches: &[Branch], value: CallValue<'_>) -> Self {
        let size = function.code.len() as u32;
        let mut decided: HashMap<u32, Option<bool>> = HashMap::new();
        for branch in branches {
            decided.insert(branch.pc, skips(branch, value));
        }
        let mut next = Vec::with_capacity(function.code.len());
        for pc in 0..function.code.len() {
            let instruction = decode_instruction(function.code[pc]);
            let skip = decided.get(&(pc as u32)).copied().flatten();
            next.push(Self::successors(
                &instruction,
                pc as u32,
                closure_upvalues(function, &instruction) as u32,
                skip,
                size,
            ));
        }
        Self { size, next }
    }

    /// TFORPREP jumps to the TFORLOOP that tests the loop; a CLOSURE steps
    /// over the instructions that name its upvalues.
    fn successors(
        instruction: &Instruction,
        pc: u32,
        upvalues: u32,
        skip: Option<bool>,
        size: u32,
    ) -> Vec<u32> {
        let at = |target: i64| target.clamp(0, i64::from(size)) as u32;
        if !instruction.known() {
            return vec![at(i64::from(pc) + 1)];
        }
        let ahead = i64::from(pc) + 1;
        match instruction.op() {
            OpCode::Return => Vec::new(),
            OpCode::Jmp | OpCode::TForPrep => {
                vec![at(ahead + i64::from(instruction.sbx))]
            }
            OpCode::Closure => vec![at(ahead + i64::from(upvalues))],
            OpCode::ForLoop => vec![at(ahead + i64::from(instruction.sbx)), at(ahead)],
            OpCode::TForLoop => vec![at(ahead), at(ahead + 1)],
            OpCode::LoadBool => vec![at(if instruction.c != 0 { ahead + 1 } else { ahead })],
            OpCode::Eq | OpCode::Lt | OpCode::Le | OpCode::Test => match skip {
                Some(skip) => vec![at(if skip { ahead + 1 } else { ahead })],
                None => vec![at(ahead), at(ahead + 1)],
            },
            _ => vec![at(ahead)],
        }
    }

    fn is_end(&self, pc: u32) -> bool {
        pc == self.size || self.next[pc as usize].is_empty()
    }

    /// Every instruction a path from `starts` reaches without going on past
    /// `avoid`; the starts count as reached.
    fn walk(&self, starts: &[u32], avoid: u32) -> Vec<bool> {
        let mut seen = vec![false; self.size as usize + 1];
        let mut open: Vec<u32> = Vec::new();
        for &pc in starts {
            if !seen[pc as usize] {
                seen[pc as usize] = true;
                open.push(pc);
            }
        }
        while let Some(pc) = open.pop() {
            if pc == self.size || pc == avoid {
                continue;
            }
            for &next in &self.next[pc as usize] {
                if !seen[next as usize] {
                    seen[next as usize] = true;
                    open.push(next);
                }
            }
        }
        seen
    }

    fn reaches(&self, target: u32, avoid: u32) -> bool {
        self.walk(&[0], avoid)[target as usize]
    }

    /// The instructions a path that leaves `from` reaches, `from` itself only
    /// where a path comes back to it.
    fn after(&self, from: u32) -> Vec<bool> {
        self.walk(&self.next[from as usize], self.size)
    }

    /// Whether an end is reached from the start without passing `avoid`.
    fn ends_without(&self, avoid: u32) -> bool {
        (0..=self.size).any(|pc| self.is_end(pc) && pc != avoid && self.reaches(pc, avoid))
    }
}

/// The reach of the instructions at `pcs` of `function`, in their order.
pub fn reach_of(
    function: &LuaFunction,
    branches: &[Branch],
    pcs: &[u32],
    value: CallValue<'_>,
) -> Vec<Reach> {
    let paths = Paths::new(function, branches, value);
    let mut out = Vec::with_capacity(pcs.len());
    for &pc in pcs {
        if pc >= paths.size || !paths.reaches(pc, paths.size) {
            out.push(Reach::Never);
        } else if paths.ends_without(pc) {
            out.push(Reach::Maybe);
        } else {
            out.push(Reach::Always);
        }
    }
    out
}

/// For each instruction at `reads`, whether one at `writes` can run before it:
/// a path from the start passes the write and goes on to the read, a loop
/// bringing a later write round in front of it. Only the tests of constants
/// are decided.
pub fn written_before(
    function: &LuaFunction,
    branches: &[Branch],
    reads: &[u32],
    writes: &[u32],
) -> Vec<bool> {
    let none: CallValue<'_> = &|_: &CallArgument| None;
    let paths = Paths::new(function, branches, none);
    let mut out = vec![false; reads.len()];
    for &write in writes {
        if write >= paths.size || !paths.reaches(write, paths.size) {
            continue;
        }
        let later = paths.after(write);
        for (index, &read) in reads.iter().enumerate() {
            out[index] |= (read as usize) < later.len() && later[read as usize];
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::assets::logic::lua::call_sites::call_flow;
    use crate::engine::assets::logic::lua::model::{MAX_ARG_SBX, MAX_STACK};
    use crate::engine::assets::logic::lua::types::LuaConstant;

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
    fn a_test_of_constants_leaves_one_path() {
        // if 1 == 1 then x = 1 else x = 2 end; return
        let function = function_of(
            vec![LuaConstant::Number(1.0)],
            vec![
                i_abc(OpCode::Eq, 1, MAX_STACK as u32, MAX_STACK as u32),
                i_asbx(OpCode::Jmp, 0, 1),
                i_abx(OpCode::LoadK, 0, 0),
                i_abc(OpCode::Return, 0, 1, 0),
            ],
        );
        let flow = call_flow(&function);
        let reach = reach_of(&function, &flow.branches, &[0, 2, 3], &|_| None);
        assert_eq!(reach[0], Reach::Always);
        assert_eq!(reach[1], Reach::Never);
        assert_eq!(reach[2], Reach::Always);
    }

    #[test]
    fn a_test_of_unknown_values_keeps_both_paths() {
        let function = function_of(
            vec![LuaConstant::Number(1.0)],
            vec![
                i_abc(OpCode::Eq, 1, 0, 1),
                i_asbx(OpCode::Jmp, 0, 1),
                i_abx(OpCode::LoadK, 0, 0),
                i_abc(OpCode::Return, 0, 1, 0),
            ],
        );
        let flow = call_flow(&function);
        let reach = reach_of(&function, &flow.branches, &[1, 2], &|_| None);
        assert_eq!(reach[0], Reach::Maybe);
        assert_eq!(reach[1], Reach::Maybe);
    }

    #[test]
    fn an_answer_of_a_call_can_decide_a_test() {
        // if GetMetaInt("Buy_Spire") == 1 then ...
        let function = function_of(
            vec![
                LuaConstant::String("GetMetaInt".to_string()),
                LuaConstant::String("Buy_Spire".to_string()),
                LuaConstant::Number(1.0),
            ],
            vec![
                i_abx(OpCode::GetGlobal, 0, 0),
                i_abx(OpCode::LoadK, 1, 1),
                i_abc(OpCode::Call, 0, 2, 2),
                i_abc(OpCode::Eq, 1, 0, (MAX_STACK + 2) as u32),
                i_asbx(OpCode::Jmp, 0, 1),
                i_abx(OpCode::LoadK, 2, 2),
                i_abc(OpCode::Return, 0, 1, 0),
            ],
        );
        let flow = call_flow(&function);
        let value: CallValue<'_> = &|argument: &CallArgument| {
            if argument.origin == "CALL" && argument.call == "GetMetaInt" {
                Some(CallArgument {
                    kind: ArgKind::Number,
                    number: 1.0,
                    ..CallArgument::default()
                })
            } else {
                None
            }
        };
        let reach = reach_of(&function, &flow.branches, &[5], value);
        assert_eq!(reach[0], Reach::Never);
    }

    #[test]
    fn a_write_before_a_read_is_seen_but_a_return_between_them_is_not() {
        // x = 1; read x (pc 1); return; read x after the return (pc 2)
        let function = function_of(
            vec![LuaConstant::Number(1.0)],
            vec![
                i_abx(OpCode::LoadK, 0, 0),
                i_abc(OpCode::Move, 0, 0, 0),
                i_abc(OpCode::Return, 0, 1, 0),
                i_abc(OpCode::Move, 0, 0, 0),
            ],
        );
        let flow = call_flow(&function);
        assert_eq!(
            written_before(&function, &flow.branches, &[1], &[0]),
            [true]
        );
        assert_eq!(
            written_before(&function, &flow.branches, &[3], &[0]),
            [false]
        );
    }
}
