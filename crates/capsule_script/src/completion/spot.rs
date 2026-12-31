use std::ops::Range;

use crate::source::{Word, WordKind, enclosing_pair};

/// The words of the language after which a new name comes.
const NAMING: [&str; 4] = ["const", "fn", "for", "let"];

/// What is being written at a place of a script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpotPlace {
    /// The name of a variable or of a function.
    Name,
    /// The field or the function of a value, which ends before the word at this position.
    Member(usize),
    /// A text that a function is given: the position of its name among the words, and the one of the text among what it is given.
    Text {
        /// The function.
        function: usize,
        /// How many others are given before.
        index: usize,
    },
}

/// Something that is being written, which another text can replace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spot {
    /// What it is.
    pub place: SpotPlace,
    /// Where it is in the script, in bytes.
    pub range: Range<usize>,
    /// Position of what is written next.
    pub cursor: usize,
}

impl Spot {
    /// Finds what is being written at a position, or nothing in a comment, a number or a text for the reader.
    #[must_use]
    pub fn at(script: &str, words: &[Word], cursor: usize) -> Option<Self> {
        let index = words.partition_point(|word| word.end < cursor);
        let touched = words.get(index).filter(|word| word.start < cursor);
        let member = |point: Option<usize>| match point {
            Some(point) if is_point(script, words, point) => SpotPlace::Member(point),
            _ => SpotPlace::Name,
        };
        let (place, range) = match touched {
            None => (member(index.checked_sub(1)), cursor..cursor),
            Some(word) => match word.kind {
                WordKind::Comment if cursor < word.end || !word.text(script).ends_with('/') => return None,
                WordKind::Number => return None,
                WordKind::Text => {
                    let text = word.text(script).strip_prefix('"')?;
                    let is_closed = !text.is_empty() && text.ends_with('"');
                    let inside = word.start + 1..word.end - usize::from(is_closed);
                    if !(inside.start..=inside.end).contains(&cursor) {
                        return None;
                    }
                    let (bracket, index) = enclosing_pair(script, words, word.start)?;
                    let function = bracket.checked_sub(1)?;
                    let is_call =
                        words[bracket].is_symbol(script, '(') && words[function].kind == WordKind::Name;
                    if !is_call {
                        return None;
                    }
                    (SpotPlace::Text { function, index }, inside)
                }
                WordKind::Name | WordKind::Keyword => (member(index.checked_sub(1)), word.range()),
                WordKind::Symbol if is_point(script, words, index) => {
                    (SpotPlace::Member(index), cursor..cursor)
                }
                WordKind::Symbol | WordKind::Comment => (SpotPlace::Name, cursor..cursor),
            },
        };
        let before = words
            .partition_point(|word| word.end <= range.start)
            .checked_sub(1);
        let is_new = before.is_some_and(|before| {
            words[before].kind == WordKind::Keyword && NAMING.contains(&words[before].text(script))
        });
        (!is_new).then_some(Self { place, range, cursor })
    }

    /// What is written before the cursor.
    #[must_use]
    pub fn written<'a>(&self, script: &'a str) -> &'a str {
        script.get(self.range.start..self.cursor).unwrap_or_default()
    }
}

/// Whether a word is the point before a field, and not one of those of a range.
fn is_point(script: &str, words: &[Word], index: usize) -> bool {
    let is_point = |index: usize| words.get(index).is_some_and(|word| word.is_symbol(script, '.'));
    is_point(index) && !is_point(index + 1) && !index.checked_sub(1).is_some_and(is_point)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::words;

    /// The spot where `|` is.
    fn spot(marked: &str) -> Option<(SpotPlace, String)> {
        let cursor = marked.find('|').expect("a mark");
        let script = marked.replace('|', "");
        let spot = Spot::at(&script, &words(&script), cursor)?;
        Some((spot.place.clone(), spot.written(&script).to_owned()))
    }

    #[test]
    fn a_name_and_a_field_are_told_apart() {
        assert_eq!(spot("let a = ab|c;"), Some((SpotPlace::Name, "ab".to_owned())));
        assert_eq!(spot("screen.la|"), Some((SpotPlace::Member(1), "la".to_owned())));
        assert_eq!(spot("screen.|;"), Some((SpotPlace::Member(1), String::new())));
        assert_eq!(spot("0..|"), Some((SpotPlace::Name, String::new())));
        assert_eq!(spot(" |"), Some((SpotPlace::Name, String::new())));
        assert_eq!(spot("let ab|"), None);
        assert_eq!(spot("for |"), None);
    }

    #[test]
    fn a_text_belongs_to_the_function_that_is_given_it() {
        let place = SpotPlace::Text {
            function: 2,
            index: 1,
        };
        assert_eq!(
            spot("layer.actor(1, \"ti|tle\")"),
            Some((
                SpotPlace::Text {
                    function: 2,
                    index: 1
                },
                "ti".to_owned()
            ))
        );
        assert_eq!(spot("layer.actor(1, \"|"), Some((place, String::new())));
        assert_eq!(spot("let a = \"ti|\";"), None);
    }

    #[test]
    fn nothing_is_written_in_a_comment_nor_in_a_number() {
        assert_eq!(spot("// a|"), None);
        assert_eq!(spot("/* a| */"), None);
        assert_eq!(spot("12|"), None);
    }
}
