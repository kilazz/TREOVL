use super::*;

impl<'a> Decompiler<'a> {
    // --- and/or and comparisons as values ----------------------------------

    /// A test met while a statement is still building its values: the units
    /// from `pc` compute a value with short circuits, possibly ending in the
    /// LOADBOOL pair that turns a comparison into true or false. Leaves the
    /// value in its register and returns the pc behind it.
    pub(super) fn parse_value_logic(&mut self, pc: i32) -> Result<i32> {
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
}
