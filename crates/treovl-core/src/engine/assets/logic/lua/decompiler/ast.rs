#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ExprKind {
    Nil,
    True,
    False,
    Number,
    String,
    Global,
    Local,
    Index,
    Call,
    Method,  // `table:name` before a call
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
pub(super) struct Expr {
    pub(super) kind: ExprKind,
    pub(super) text: String, // name, string value or operator
    pub(super) number: f64,
    pub(super) kids: Vec<Expr>, // operands, arguments or items
    pub(super) multret: bool,   // a call that hands on all of its results
    pub(super) line: i32,
}

impl Default for Expr {
    fn default() -> Self {
        Self::make(ExprKind::Nil, "")
    }
}

impl Expr {
    pub(super) fn make(kind: ExprKind, text: impl Into<String>) -> Self {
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
pub(super) enum StmtKind {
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
pub(super) struct Stmt {
    pub(super) kind: StmtKind,
    pub(super) line: i32,              // line of the first instruction
    pub(super) last_line: i32,         // line of the instruction that ends it (its last token)
    pub(super) targets: Vec<Expr>,     // Assign
    pub(super) names: Vec<String>,     // Local, ForNum (the loop variable)
    pub(super) values: Vec<Expr>,      // Call, Assign, Local, Return, ForNum
    pub(super) conds: Vec<Expr>,       // If (one per branch), While, Repeat
    pub(super) cond_lines: Vec<i32>,   // If: line of each condition
    pub(super) blocks: Vec<Vec<Stmt>>, // If: one per branch plus the else part
    /// If: for each branch, the line of the jump that closes it (the token
    /// consumed last before `else` or `elseif` gave it that line); 0 for a
    /// branch nothing jumps out of.
    pub(super) close_lines: Vec<i32>,
    pub(super) has_else: bool,
}

impl Stmt {
    pub(super) fn new(kind: StmtKind, line: i32) -> Self {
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
