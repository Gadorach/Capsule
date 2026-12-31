use std::fmt;

const START: char = '{';
const END: char = '}';
const COLOUR: &str = "colour";

/// What is written between braces among the letters of a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextMark {
    /// `{colour 21}` gives a colour of the palette to what follows, and `{colour}` the usual one of the text.
    Colour(Option<usize>),
    /// `{0}` stands for what the game puts there.
    Variable(usize),
}

impl TextMark {
    /// The mark that a text starts with, and the length of what it is written with.
    #[must_use]
    pub fn first(written: &str) -> Option<(Self, usize)> {
        let (inside, _) = written.strip_prefix(START)?.split_once(END)?;
        let mark = match inside.strip_prefix(COLOUR) {
            Some("") => Self::Colour(None),
            Some(number) => Self::Colour(Some(number.strip_prefix(' ')?.parse().ok()?)),
            None => Self::Variable(inside.parse().ok()?),
        };
        Some((mark, START.len_utf8() + inside.len() + END.len_utf8()))
    }
}

impl fmt::Display for TextMark {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Colour(None) => write!(formatter, "{START}{COLOUR}{END}"),
            Self::Colour(Some(number)) => write!(formatter, "{START}{COLOUR} {number}{END}"),
            Self::Variable(number) => write!(formatter, "{START}{number}{END}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_is_read_as_it_is_written() {
        for mark in [
            TextMark::Colour(None),
            TextMark::Colour(Some(21)),
            TextMark::Variable(3),
        ] {
            let written = mark.to_string();
            assert_eq!(TextMark::first(&written), Some((mark, written.len())));
            assert_eq!(
                TextMark::first(&format!("{written} and more}}")),
                Some((mark, written.len()))
            );
        }
    }

    #[test]
    fn anything_else_between_braces_is_no_mark() {
        for written in ["", "{", "{}", "{name}", "{colour21}", "{colour red}", "a{0}"] {
            assert_eq!(TextMark::first(written), None, "{written}");
        }
    }
}
