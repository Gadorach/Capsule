use super::{Selection, TextChange};
use crate::source::{Word, WordKind};

const QUOTE: char = '"';
const PAIRS: [(char, char); 4] = [('(', ')'), ('[', ']'), ('{', '}'), (QUOTE, QUOTE)];

/// What a letter changes besides being written, if it does.
///
/// A bracket or a quote comes with the one that closes it, which is not written again when it is already there.
#[must_use]
pub fn typed(script: &str, words: &[Word], selection: Selection, letter: char) -> Option<TextChange> {
    let range = selection.range();
    let next = script[range.end..].chars().next();
    if range.is_empty() && next == Some(letter) && PAIRS.iter().any(|&(_, closing)| closing == letter) {
        let selection = Selection::at(range.end + letter.len_utf8());
        return Some(TextChange {
            range,
            text: String::new(),
            selection,
        });
    }
    let &(opening, closing) = PAIRS.iter().find(|&&(opening, _)| opening == letter)?;
    if is_text(words, range.start) {
        return None;
    }
    let selected = &script[range.clone()];
    let is_before_word = next.is_some_and(|next| next.is_alphanumeric() || next == '_' || next == QUOTE);
    if selected.is_empty() && is_before_word {
        return None;
    }
    let start = range.start + opening.len_utf8();
    let selection = Selection {
        anchor: start,
        cursor: start + selected.len(),
    };
    Some(TextChange {
        text: format!("{opening}{selected}{closing}"),
        range,
        selection,
    })
}

/// Erases both brackets, or both quotes, when nothing is between them.
#[must_use]
pub fn erased(script: &str, selection: Selection) -> Option<TextChange> {
    let range = selection.range();
    let last = script[..range.start].chars().next_back()?;
    let next = script[range.end..].chars().next()?;
    let is_empty_pair = range.is_empty() && PAIRS.contains(&(last, next));
    is_empty_pair.then(|| {
        let start = range.start - last.len_utf8();
        TextChange::write(start..range.end + next.len_utf8(), String::new())
    })
}

/// Whether a position is in a comment or in a text.
fn is_text(words: &[Word], position: usize) -> bool {
    let index = words.partition_point(|word| word.end < position);
    let mut around = words.iter().skip(index).take_while(|word| word.start < position);
    around.any(|word| match word.kind {
        WordKind::Comment => true,
        WordKind::Text => position < word.end,
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::super::text_change::tests::{changed, marked};
    use super::*;
    use crate::source::words;

    fn after(text: &str, letter: char) -> Option<String> {
        let (script, selection) = marked(text);
        let change = typed(&script, &words(&script), selection, letter)?;
        Some(changed(&script, &change))
    }

    #[test]
    fn a_bracket_comes_with_the_one_that_closes_it() {
        assert_eq!(after("a|", '(').as_deref(), Some("a(|)"));
        assert_eq!(after("a(|)", ')').as_deref(), Some("a()|"));
        assert_eq!(after("a = «b + c»;", '(').as_deref(), Some("a = («b + c»);"));
        assert_eq!(after("a(|b", '('), None);
        assert_eq!(after("a|", ')'), None);
    }

    #[test]
    fn a_text_is_only_closed_once() {
        assert_eq!(after("a = |;", '"').as_deref(), Some("a = \"|\";"));
        assert_eq!(after("a = \"b|\";", '"').as_deref(), Some("a = \"b\"|;"));
        assert_eq!(after("\"a|b\"", '('), None);
        assert_eq!(after("// a|", '"'), None);
    }

    #[test]
    fn an_empty_pair_is_erased_at_once() {
        let erased = |text| {
            let (script, selection) = marked(text);
            Some(changed(&script, &erased(&script, selection)?))
        };
        assert_eq!(erased("a(|)").as_deref(), Some("a|"));
        assert_eq!(erased("a(|b)"), None);
        assert_eq!(erased("|"), None);
    }
}
