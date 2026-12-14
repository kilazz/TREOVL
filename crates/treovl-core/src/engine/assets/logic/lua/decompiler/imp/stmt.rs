use super::*;

impl<'a> Decompiler<'a> {
    // --- statements --------------------------------------------------------

    /// The statements of [start, end). `loop_exit` is where a break of the
    /// enclosing loop jumps to, -1 outside loops.
    pub(super) fn parse_block(
        &mut self,
        start: i32,
        end: i32,
        loop_exit: i32,
    ) -> Result<Vec<Stmt>> {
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
    pub(super) fn parse_statement(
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
}
