use std::ops::Range;

use super::WordKind;

/// A word of a script, the spaces being between two of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Word {
    /// What it is.
    pub kind: WordKind,
    /// Position of its first byte.
    pub start: usize,
    /// Position after its last byte.
    pub end: usize,
}

impl Word {
    /// Where it is in the script, in bytes.
    #[must_use]
    pub const fn range(&self) -> Range<usize> {
        self.start..self.end
    }

    /// What is written.
    #[must_use]
    pub fn text<'a>(&self, script: &'a str) -> &'a str {
        script.get(self.range()).unwrap_or_default()
    }

    /// Whether it is a name that is written so.
    #[must_use]
    pub fn is_name(&self, script: &str, name: &str) -> bool {
        self.kind == WordKind::Name && self.text(script) == name
    }

    /// Whether it is a symbol that is written so.
    #[must_use]
    pub fn is_symbol(&self, script: &str, symbol: char) -> bool {
        self.kind == WordKind::Symbol && self.text(script).starts_with(symbol)
    }
}
