use super::*;

impl<'a> Decompiler<'a> {
    // --- conditions --------------------------------------------------------

    /// The run of tests starting at `pc`: each unit is its operand code, the
    /// test and the jump. Stops at the first instruction that cannot belong
    /// to a condition. With `skip_values` a test that only computes a value
    /// (and/or, a comparison turned into a boolean) counts as operand code
    /// together with everything up to the end of that value.
    pub(super) fn scan_units(&self, pc: i32, end: i32, skip_values: bool) -> Vec<Unit> {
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
    pub(super) fn value_logic_end(&self, p: i32) -> Option<i32> {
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
    pub(super) fn condition_length(&self, units: &[Unit]) -> usize {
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
    pub(super) fn nested_split(&self, units: &[Unit], m: usize, end: i32) -> usize {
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
    pub(super) fn unit_condition(&mut self, u: &Unit, jump: bool) -> Result<Expr> {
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

    pub(super) fn join(kind: ExprKind, left: Expr, right: Expr, ln: i32) -> Expr {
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

    pub(super) fn run_operands(&mut self, from: i32, to: i32) -> Result<()> {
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
    pub(super) fn parse_units(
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
    pub(super) fn jumps_when_true(&self, u: &Unit) -> bool {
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
    pub(super) fn parse_if(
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
    pub(super) fn while_end(&self, pc: i32, end: i32) -> i32 {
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

    pub(super) fn parse_while(&mut self, pc: i32, end: i32, out: &mut Vec<Stmt>) -> Result<i32> {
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
    pub(super) fn repeat_end(&self, pc: i32, end: i32) -> i32 {
        let mut last = -1;
        for p in pc..end {
            if self.op_at(p) == Some(OpCode::Jmp) && self.jump_target(p) == pc {
                last = p;
            }
        }
        last
    }

    pub(super) fn parse_repeat(&mut self, pc: i32, until: i32, out: &mut Vec<Stmt>) -> Result<i32> {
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
    pub(super) fn for_header_from(&self, pc: i32, end: i32) -> i32 {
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
    pub(super) fn tfor_header_from(&self, pc: i32, end: i32) -> i32 {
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

    pub(super) fn parse_for(&mut self, pc: i32, header: i32, out: &mut Vec<Stmt>) -> Result<i32> {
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

    pub(super) fn parse_tfor(&mut self, pc: i32, header: i32, out: &mut Vec<Stmt>) -> Result<i32> {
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
}
