use std::ops::Range;

/// What is selected in a text, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Selection {
    /// Where it was begun.
    pub anchor: usize,
    /// Where it goes, which is where the text is written.
    pub cursor: usize,
}

impl Selection {
    /// Nothing, the text being written at a position.
    #[must_use]
    pub const fn at(position: usize) -> Self {
        Self {
            anchor: position,
            cursor: position,
        }
    }

    /// A part of the text, which is written at its end.
    #[must_use]
    pub const fn of(range: Range<usize>) -> Self {
        Self {
            anchor: range.start,
            cursor: range.end,
        }
    }

    /// What is selected, from its first byte to its last one.
    #[must_use]
    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }
}
