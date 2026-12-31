use std::ops::Range;

/// Where the lines of a text are, both being counted from 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextLines {
    /// Position of the first byte of each line.
    starts: Vec<usize>,
    /// Bytes in the text.
    length: usize,
}

impl TextLines {
    /// Finds the lines of a text, which always has one.
    #[must_use]
    pub fn new(text: &str) -> Self {
        let next = text.match_indices('\n').map(|(position, _)| position + 1);
        Self {
            starts: std::iter::once(0).chain(next).collect(),
            length: text.len(),
        }
    }

    /// Number of lines.
    #[must_use]
    pub const fn count(&self) -> usize {
        self.starts.len()
    }

    /// The line that has a byte, the last one when there are not so many bytes.
    #[must_use]
    pub fn line_of(&self, position: usize) -> usize {
        self.starts.partition_point(|&start| start <= position) - 1
    }

    /// Where a line is, without what ends it, the last one when there are not so many lines.
    #[must_use]
    pub fn range(&self, line: usize) -> Range<usize> {
        let line = line.min(self.count() - 1);
        let end = self.starts.get(line + 1).map_or(self.length, |next| next - 1);
        self.starts[line]..end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_position_is_on_a_line() {
        let lines = TextLines::new("one\ntwo\n");
        assert_eq!(lines.count(), 3);
        assert_eq!(
            [0, 3, 4, 7, 8, 90].map(|at| lines.line_of(at)),
            [0, 0, 1, 1, 2, 2]
        );
        assert_eq!(
            [0, 1, 2, 9].map(|line| lines.range(line)),
            [0..3, 4..7, 8..8, 8..8]
        );
    }

    #[test]
    fn an_empty_text_has_a_line() {
        let lines = TextLines::new("");
        assert_eq!((lines.count(), lines.range(0)), (1, 0..0));
    }
}
