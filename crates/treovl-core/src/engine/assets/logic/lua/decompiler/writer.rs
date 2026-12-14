/// Tokens placed on absolute lines. A token asked for a line beyond the
/// current one starts that line; any other token continues the current line.
/// Only the lines that hold text are kept, the blank ones between them come
/// back in `text()`.
#[derive(Debug)]
pub(super) struct Writer {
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
    pub(super) fn advance(&mut self, line: i32) {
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

    pub(super) fn put(&mut self, text: &str, line: i32, depth: i32) {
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
    pub(super) fn glue(&mut self) {
        self.glue = true;
    }

    pub(super) fn current(&self) -> i32 {
        self.current
    }

    pub(super) fn text(&self) -> String {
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
