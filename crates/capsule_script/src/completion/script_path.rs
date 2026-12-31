use super::PathPart;
use crate::source::{Word, WordKind, matching_pair};

/// A value a script reaches by its name, then by the fields and the functions that lead to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ScriptPath<'a> {
    /// The steps, the first one being the name of a variable or of a function.
    pub(super) parts: Vec<PathPart<'a>>,
    /// Position after its last word.
    pub(super) end: usize,
}

/// The text between quotes, or nothing when it is something else.
fn quoted<'a>(script: &'a str, word: Option<&Word>) -> Option<&'a str> {
    let word = word.filter(|word| word.kind == WordKind::Text)?;
    word.text(script).strip_prefix('"')?.strip_suffix('"')
}

/// The word after the bracket that closes the one at a position.
fn after_pair(script: &str, words: &[Word], opening: usize) -> Option<usize> {
    let pair = matching_pair(script, words, words.get(opening)?.end)?;
    let is_right = pair[0] == words[opening];
    is_right.then(|| words.partition_point(|word| word.start <= pair[1].start))
}

impl<'a> ScriptPath<'a> {
    /// Reads the value that begins with a word.
    pub(super) fn read(script: &'a str, words: &[Word], start: usize) -> Option<Self> {
        let is_symbol = |index: usize, symbol| {
            let word = words.get(index);
            word.is_some_and(|word| word.is_symbol(script, symbol))
        };
        let mut parts = Vec::new();
        let mut at = start;
        loop {
            let word = words.get(at)?;
            if !matches!(word.kind, WordKind::Name | WordKind::Keyword) {
                return None;
            }
            let name = word.text(script);
            at += 1;
            if is_symbol(at, '(') {
                parts.push(PathPart::Call(name, quoted(script, words.get(at + 1))));
                at = after_pair(script, words, at)?;
            } else {
                parts.push(PathPart::Field(name));
            }
            while is_symbol(at, '[') {
                parts.push(PathPart::Index(quoted(script, words.get(at + 1))));
                at = after_pair(script, words, at)?;
            }
            if !is_symbol(at, '.') || is_symbol(at + 1, '.') {
                return Some(Self { parts, end: at });
            }
            at += 1;
        }
    }

    /// Reads the value that ends just before the word at a position, which is the point after it.
    pub(super) fn before(script: &'a str, words: &[Word], point: usize) -> Option<Self> {
        let mut start = point.checked_sub(1)?;
        loop {
            let word = words[start];
            if word.is_symbol(script, ')') || word.is_symbol(script, ']') {
                let pair = matching_pair(script, words, word.end)?;
                let opening = words.partition_point(|word| word.start < pair[0].start);
                start = opening.checked_sub(1)?;
                continue;
            }
            if !matches!(word.kind, WordKind::Name | WordKind::Keyword) {
                return None;
            }
            match start
                .checked_sub(1)
                .filter(|&point| words[point].is_symbol(script, '.'))
            {
                Some(point) => start = point.checked_sub(1)?,
                None => break,
            }
        }
        Self::read(script, &words[..point], start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::words;

    #[test]
    fn a_path_is_read_from_its_end() {
        let script = "let a = screen.definitions(\"tables\").menu[\"x\"][0].look.";
        let words = words(script);
        let path = ScriptPath::before(script, &words, words.len() - 1).expect("a path");
        let expected = [
            PathPart::Field("screen"),
            PathPart::Call("definitions", Some("tables")),
            PathPart::Field("menu"),
            PathPart::Index(Some("x")),
            PathPart::Index(None),
            PathPart::Field("look"),
        ];
        assert_eq!(path.parts, expected);
    }

    #[test]
    fn what_is_not_a_value_with_a_name_is_not_a_path() {
        for script in ["1.", "(a + b).", "[1].", "."] {
            let words = words(script);
            assert_eq!(
                ScriptPath::before(script, &words, words.len() - 1),
                None,
                "{script}"
            );
        }
    }
}
