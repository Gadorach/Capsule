use super::{Word, WordKind};

const PAIRS: [(char, char); 3] = [('(', ')'), ('[', ']'), ('{', '}')];

/// Whether a word is a bracket that opens or closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Opens,
    Closes,
}

fn side(script: &str, word: &Word) -> Option<Side> {
    if word.kind != WordKind::Symbol {
        return None;
    }
    // What begins an expression in a text ends with its brace.
    let symbol = word.text(script).chars().next_back()?;
    PAIRS.iter().find_map(|&(opening, closing)| {
        if symbol == opening {
            Some(Side::Opens)
        } else {
            (symbol == closing).then_some(Side::Closes)
        }
    })
}

/// Whether a bracket closes another one.
fn closes(script: &str, opening: &Word, closing: &Word) -> bool {
    let symbols = opening.text(script).chars().next_back();
    let symbols = symbols.zip(closing.text(script).chars().next());
    symbols.is_some_and(|pair| PAIRS.contains(&pair))
}

/// The bracket that touches a position and the one it goes with, or nothing when either is missing.
#[must_use]
pub fn matching_pair(script: &str, words: &[Word], position: usize) -> Option<[Word; 2]> {
    let after = words.partition_point(|word| word.end < position);
    let touching = words.iter().enumerate().skip(after);
    let mut touching = touching.take_while(|(_, word)| word.start <= position);
    let (index, side) = touching.find_map(|(index, word)| Some((index, side(script, word)?)))?;
    let mut depth = 0_usize;
    let mut other = |word: &&Word| {
        match self::side(script, word) {
            Some(found) if found == side => depth += 1,
            Some(_) => depth -= 1,
            None => return false,
        }
        depth == 0
    };
    let bracket = words[index];
    let pair = match side {
        Side::Opens => [bracket, *words[index..].iter().find(&mut other)?],
        Side::Closes => [*words[..=index].iter().rev().find(&mut other)?, bracket],
    };
    closes(script, &pair[0], &pair[1]).then_some(pair)
}

/// The last bracket still open at a position, and the number of commas since then that are not inside others.
#[must_use]
pub fn enclosing_pair(script: &str, words: &[Word], position: usize) -> Option<(usize, usize)> {
    let before = words.partition_point(|word| word.end <= position);
    let mut depth = 0_usize;
    let mut commas = 0;
    for index in (0..before).rev() {
        match side(script, &words[index]) {
            Some(Side::Closes) => depth += 1,
            Some(Side::Opens) if depth == 0 => return Some((index, commas)),
            Some(Side::Opens) => depth -= 1,
            None if depth == 0 && words[index].is_symbol(script, ',') => commas += 1,
            None => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::words;

    fn pair(script: &str, position: usize) -> Option<[usize; 2]> {
        let pair = matching_pair(script, &words(script), position)?;
        Some(pair.map(|word| word.start))
    }

    #[test]
    fn a_bracket_is_found_from_either_side() {
        let script = "f(a[1], \")\", { b })";
        for position in [1, 2, 19] {
            assert_eq!(pair(script, position), Some([1, 18]), "{position}");
        }
        assert_eq!(pair(script, 18), Some([13, 17]));
        assert_eq!(pair(script, 4), Some([3, 5]));
        assert_eq!(pair(script, 0), None);
    }

    #[test]
    fn brackets_that_do_not_go_together_are_not_a_pair() {
        assert_eq!(pair("(a]", 0), None);
        assert_eq!(pair("(a", 0), None);
        assert_eq!(pair("a)", 1), None);
    }

    #[test]
    fn the_call_around_a_position_tells_which_value_is_written() {
        let script = "play(actor, [1, 2], ";
        let words = words(script);
        assert_eq!(enclosing_pair(script, &words, script.len()), Some((1, 2)));
        assert_eq!(enclosing_pair(script, &words, 15), Some((4, 1)));
        assert_eq!(enclosing_pair(script, &words, 2), None);
    }
}
