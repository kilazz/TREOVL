use super::*;
mod control;
mod emit;
mod stmt;
mod value;

impl<'a> Decompiler<'a> {
    pub(super) fn new(f: &'a LuaFunction) -> Result<Self> {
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

    pub(super) fn run(&mut self) -> Result<String> {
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
                OpCode::SetListO | OpCode::Close => {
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
}
