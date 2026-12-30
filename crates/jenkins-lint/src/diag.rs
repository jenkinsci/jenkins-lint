use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Pos {
    pub line: usize,
    pub col: usize,
}

impl Pos {
    /// One character on, in the same line.
    pub fn next(self) -> Pos {
        Pos { col: self.col + 1, ..self }
    }
}

/// A range of source text, from `start` up to but not including `end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Span {
    pub start: Pos,
    pub end: Pos,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub pos: Pos,
    /// Where it ends: after the token at `pos`, or one character on.
    pub end: Pos,
    pub severity: Severity,
    pub message: String,
    /// What it is about, for SARIF, JSON and ignore comments: a code of
    /// steps::CODES, or None for syntax and structure.
    pub code: Option<&'static str>,
}

/// The result of checking one file.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub diagnostics: Vec<Diagnostic>,
    /// A `pipeline { }` block was found and checked. False for scripted
    /// Pipelines, plain Groovy and files that do not parse.
    pub declarative: bool,
}

impl Diagnostic {
    pub fn error(pos: Pos, message: impl Into<String>) -> Self {
        Diagnostic {
            pos,
            end: pos.next(),
            severity: Severity::Error,
            message: message.into(),
            code: None,
        }
    }
    pub fn warning(pos: Pos, message: impl Into<String>) -> Self {
        Diagnostic {
            pos,
            end: pos.next(),
            severity: Severity::Warning,
            message: message.into(),
            code: None,
        }
    }
    pub fn code(self, code: &'static str) -> Self {
        Diagnostic { code: Some(code), ..self }
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Severity::Error => write!(f, "error"),
            Severity::Warning => write!(f, "warning"),
        }
    }
}
