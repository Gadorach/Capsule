use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_script::source::{ScriptOutline, TextLines, Word, words};

use super::{LineChange, ScriptSource, changed_lines};

/// What the text of a script is made of.
#[derive(Debug, Clone)]
pub struct ScriptReading {
    /// Its words.
    pub words: Vec<Word>,
    /// Its lines.
    pub lines: TextLines,
    /// Its functions.
    pub outline: Arc<ScriptOutline>,
    /// The lines that are not those of the original.
    pub changes: BTreeMap<usize, LineChange>,
}

impl ScriptReading {
    /// Reads a text.
    pub fn new(text: &str, source: &ScriptSource) -> Self {
        let words = words(text);
        let outline = Arc::new(ScriptOutline::of_words(text, &words));
        let original = source.original.as_deref();
        Self {
            lines: TextLines::new(text),
            changes: original
                .map(|original| changed_lines(original, text))
                .unwrap_or_default(),
            words,
            outline,
        }
    }

    /// Position of a letter of a line, both being counted from 0, or the closest one that exists.
    pub fn position(&self, text: &str, line: usize, column: usize) -> usize {
        let range = self.lines.range(line);
        let written = text.get(range.clone()).unwrap_or_default();
        let letter = written.char_indices().nth(column);
        range.start + letter.map_or(written.len(), |(position, _)| position)
    }

    /// The line and the letter of a position, both being counted from 0.
    pub fn place(&self, text: &str, position: usize) -> (usize, usize) {
        let line = self.lines.line_of(position);
        let start = self.lines.range(line).start;
        let before = text.get(start..position).unwrap_or_default();
        (line, before.chars().count())
    }

    /// Position among the words of the one that touches a position.
    pub fn word_at(&self, position: usize) -> Option<usize> {
        let index = self.words.partition_point(|word| word.end < position);
        let mut touching = (index..self.words.len()).take_while(|&index| self.words[index].start <= position);
        let first = touching.next()?;
        // The word that begins at the position is told rather than the bracket that ends there.
        let is_symbol = |index: usize| self.words[index].kind == capsule_script::source::WordKind::Symbol;
        Some(touching.next().filter(|_| is_symbol(first)).unwrap_or(first))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_counted_in_letters() {
        let text = "été();\n  \"é\" + a";
        let reading = ScriptReading::new(text, &ScriptSource::default());
        let position = text.rfind('a').expect("a letter");
        assert_eq!(reading.place(text, position), (1, 8));
        assert_eq!(reading.position(text, 1, 8), position);
        assert_eq!(reading.position(text, 1, 90), text.len());
        assert_eq!(reading.position(text, 90, 0), text.find("  ").expect("a line"));
    }

    #[test]
    fn a_word_is_told_rather_than_its_bracket() {
        let text = "f(a)";
        let reading = ScriptReading::new(text, &ScriptSource::default());
        let word = |position| {
            let word = reading.word_at(position).map(|index| reading.words[index]);
            word.map(|word| word.text(text))
        };
        assert_eq!([0, 1, 2, 3].map(word), ["f", "f", "a", "a"].map(Some));
        assert_eq!(word(4), Some(")"));
    }
}
