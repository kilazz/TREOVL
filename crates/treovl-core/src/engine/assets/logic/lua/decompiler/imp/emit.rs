use super::*;

impl<'a> Decompiler<'a> {
    // --- emission ----------------------------------------------------------

    pub(super) fn emit(&mut self, body: &[Stmt], return_line: i32) -> String {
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
