use std::ops::Range;

use super::{Selection, TextChange};

/// Something that is looked for in a text.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Search {
    /// What is looked for.
    pub wanted: String,
    /// Whether small and capital letters are different.
    pub follows_case: bool,
    /// Whether only whole words are found.
    pub is_whole: bool,
}

impl Search {
    /// Where it is, in bytes.
    #[must_use]
    pub fn places(&self, script: &str) -> Vec<Range<usize>> {
        let letters: Vec<_> = self.wanted.chars().map(|letter| self.folded(letter)).collect();
        let Some(&first) = letters.first() else {
            return Vec::new();
        };
        let mut found = Vec::new();
        let mut end = 0;
        for (start, letter) in script.char_indices() {
            if start < end || self.folded(letter) != first {
                continue;
            }
            let after = self
                .end_of(&script[start..], &letters)
                .map(|length| start + length);
            if let Some(after) = after.filter(|&after| !self.is_whole || is_word(script, start..after)) {
                found.push(start..after);
                end = after;
            }
        }
        found
    }

    /// Writes something else everywhere it is, or nothing when it is nowhere.
    #[must_use]
    pub fn replace_all(&self, script: &str, written: &str) -> Option<TextChange> {
        let places = self.places(script);
        let range = places.first()?.start..places.last()?.end;
        let mut text = String::new();
        let mut last = range.start;
        for place in places {
            text.push_str(&script[last..place.start]);
            text.push_str(written);
            last = place.end;
        }
        let selection = Selection::at(range.start + text.len());
        Some(TextChange {
            range,
            text,
            selection,
        })
    }

    /// Length of what begins a text, when it is what is looked for.
    fn end_of(&self, text: &str, letters: &[char]) -> Option<usize> {
        let mut written = text.char_indices();
        for wanted in letters {
            written
                .next()
                .filter(|(_, letter)| self.folded(*letter) == *wanted)?;
        }
        Some(written.next().map_or(text.len(), |(end, _)| end))
    }

    /// The letter that stands for a letter of either case.
    fn folded(&self, letter: char) -> char {
        if self.follows_case {
            letter
        } else {
            letter.to_lowercase().next().unwrap_or(letter)
        }
    }
}

/// Whether a part of a text has no letter just before nor just after it.
fn is_word(text: &str, range: Range<usize>) -> bool {
    let is_letter = |letter: char| letter.is_alphanumeric() || letter == '_';
    let before = text[..range.start].chars().next_back();
    let after = text[range.end..].chars().next();
    !before.is_some_and(is_letter) && !after.is_some_and(is_letter)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search(wanted: &str) -> Search {
        Search {
            wanted: wanted.to_owned(),
            ..Search::default()
        }
    }

    #[test]
    fn a_word_is_found_everywhere() {
        let script = "Étage étages, étage_2 l'étage";
        assert_eq!(search("étage").places(script).len(), 4);
        let exact = Search {
            follows_case: true,
            ..search("étage")
        };
        assert_eq!(exact.places(script).len(), 3);
        let whole = Search {
            is_whole: true,
            ..search("étage")
        };
        let places: Vec<_> = whole
            .places(script)
            .into_iter()
            .map(|place| &script[place])
            .collect();
        assert_eq!(places, ["Étage", "étage"]);
        assert!(search("").places(script).is_empty());
        assert_eq!(search("aa").places("aaaaa"), [0..2, 2..4]);
    }

    #[test]
    fn everything_is_replaced_at_once() {
        let mut script = "one two one".to_owned();
        let change = search("one").replace_all(&script, "three").expect("a change");
        change.apply(&mut script);
        assert_eq!(script, "three two three");
        assert_eq!(change.selection, Selection::at(script.len()));
        assert_eq!(search("four").replace_all(&script, ""), None);
    }
}
