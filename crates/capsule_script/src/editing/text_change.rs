use std::ops::Range;

use super::Selection;

/// Something that is replaced in a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextChange {
    /// What is replaced, in bytes.
    pub range: Range<usize>,
    /// What takes its place.
    pub text: String,
    /// What is selected afterwards.
    pub selection: Selection,
}

impl TextChange {
    /// Writes something instead of a part of the text, and goes after it.
    #[must_use]
    pub fn write(range: Range<usize>, text: String) -> Self {
        let selection = Selection::at(range.start + text.len());
        Self {
            range,
            text,
            selection,
        }
    }

    /// Changes the text.
    pub fn apply(&self, script: &mut String) {
        script.replace_range(self.range.clone(), &self.text);
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Reads a text where `«` and `»` are around what is selected, or `|` where the text is written.
    pub fn marked(marked: &str) -> (String, Selection) {
        let place = |mark: char| marked.find(mark);
        let selection = match (place('«'), place('»')) {
            (Some(start), Some(end)) => Selection::of(start..end - '«'.len_utf8()),
            _ => Selection::at(place('|').expect("a mark")),
        };
        (marked.replace(['«', '»', '|'], ""), selection)
    }

    /// Writes a text with what is selected after a change.
    pub fn changed(script: &str, change: &TextChange) -> String {
        let mut script = script.to_owned();
        change.apply(&mut script);
        let range = change.selection.range();
        if range.is_empty() {
            script.insert(range.start, '|');
        } else {
            script.insert(range.end, '»');
            script.insert(range.start, '«');
        }
        script
    }

    #[test]
    fn what_is_written_is_followed_by_the_cursor() {
        let change = TextChange::write(2..4, "xyz".to_owned());
        assert_eq!(changed("a bc d", &change), "a xyz| d");
    }
}
