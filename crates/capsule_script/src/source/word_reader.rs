use rhai::Token;

use super::{Word, WordKind};

/// The value a function is called on, which the language does not count among its words.
const THIS: &str = "this";
const LINE_COMMENT: &str = "//";
const COMMENT_START: &str = "/*";
const COMMENT_END: &str = "*/";
/// What begins an expression in a text between backquotes.
const EXPRESSION_START: &str = "${";
const TEXT_QUOTE: char = '"';
const CHARACTER_QUOTE: char = '\'';
const BACKQUOTE: char = '`';
const ESCAPE: char = '\\';
/// What is around the quotes of a text in which nothing is escaped.
const RAW_MARK: char = '#';
/// Letters that tell how a number is raised, which a sign can follow.
const EXPONENTS: [char; 2] = ['e', 'E'];
/// What the numbers written in another base begin with.
const BASES: [&str; 6] = ["0x", "0X", "0b", "0B", "0o", "0O"];

/// Reads the words of a script, whatever is wrong in it.
#[must_use]
pub fn words(script: &str) -> Vec<Word> {
    let mut reader = WordReader {
        script,
        position: 0,
        words: Vec::new(),
        expressions: Vec::new(),
    };
    while let Some(first) = reader.next_letter() {
        reader.read(first);
    }
    reader.words
}

/// Goes through a script from its beginning to its end.
struct WordReader<'a> {
    script: &'a str,
    /// Position of the byte to read.
    position: usize,
    words: Vec<Word>,
    /// Braces that are open in each expression that is inside a text, the last one being read.
    expressions: Vec<usize>,
}

impl<'a> WordReader<'a> {
    fn rest(&self) -> &'a str {
        self.script.get(self.position..).unwrap_or_default()
    }

    fn next_letter(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn read(&mut self, first: char) {
        let rest = self.rest();
        if first.is_whitespace() {
            self.position += first.len_utf8();
        } else if rest.starts_with(LINE_COMMENT) {
            self.add(WordKind::Comment, line_length(rest));
        } else if rest.starts_with(COMMENT_START) {
            self.add(WordKind::Comment, comment_length(rest));
        } else if first.is_ascii_alphabetic() || first == '_' {
            let length = rest.find(|letter: char| !is_in_name(letter));
            let length = length.unwrap_or(rest.len());
            let is_keyword = Token::lookup_symbol_from_syntax(&rest[..length]).is_some();
            let is_keyword = is_keyword || &rest[..length] == THIS;
            let kind = if is_keyword {
                WordKind::Keyword
            } else {
                WordKind::Name
            };
            self.add(kind, length);
        } else if first.is_ascii_digit() {
            self.add(WordKind::Number, number_length(rest));
        } else if let Some(length) = raw_text_length(rest) {
            self.add(WordKind::Text, length);
        } else if first == TEXT_QUOTE || first == CHARACTER_QUOTE {
            self.add(WordKind::Text, quoted_length(rest, first));
        } else if first == BACKQUOTE {
            self.read_written_text(first.len_utf8());
        } else {
            self.read_symbol(first);
        }
    }

    fn add(&mut self, kind: WordKind, length: usize) {
        let start = self.position;
        self.position += length;
        self.words.push(Word {
            kind,
            start,
            end: self.position,
        });
    }

    /// Reads a text between backquotes up to its end or to the next expression, `opening` being the length of what it begins with.
    fn read_written_text(&mut self, opening: usize) {
        let rest = self.rest();
        let inside = rest.get(opening..).unwrap_or_default();
        let quote = inside.find(BACKQUOTE);
        let expression = inside.find(EXPRESSION_START);
        match (quote, expression) {
            (quote, Some(expression)) if quote.is_none_or(|quote| expression < quote) => {
                self.add(WordKind::Text, opening + expression);
                self.add(WordKind::Symbol, EXPRESSION_START.len());
                self.expressions.push(0);
            }
            (Some(quote), _) => self.add(WordKind::Text, opening + quote + BACKQUOTE.len_utf8()),
            (None, _) => self.add(WordKind::Text, rest.len()),
        }
    }

    /// Reads a symbol, the brace that ends an expression being followed by the rest of its text.
    fn read_symbol(&mut self, symbol: char) {
        self.add(WordKind::Symbol, symbol.len_utf8());
        let Some(open) = self.expressions.last_mut() else {
            return;
        };
        match (symbol, *open) {
            ('{', _) => *open += 1,
            ('}', 0) => {
                self.expressions.pop();
                if !self.rest().is_empty() {
                    self.read_written_text(0);
                }
            }
            ('}', _) => *open -= 1,
            _ => {}
        }
    }
}

const fn is_in_name(letter: char) -> bool {
    letter.is_ascii_alphanumeric() || letter == '_'
}

/// Bytes before the end of the line.
fn line_length(text: &str) -> usize {
    text.find(['\n', '\r']).unwrap_or(text.len())
}

/// Bytes of a comment that can have other ones inside.
fn comment_length(text: &str) -> usize {
    let mut depth = 0_usize;
    let mut position = 0;
    while let Some(rest) = text.get(position..).filter(|rest| !rest.is_empty()) {
        if rest.starts_with(COMMENT_START) {
            depth += 1;
            position += COMMENT_START.len();
        } else if rest.starts_with(COMMENT_END) {
            depth -= 1;
            position += COMMENT_END.len();
            if depth == 0 {
                return position;
            }
        } else {
            position += rest.chars().next().map_or(rest.len(), char::len_utf8);
        }
    }
    text.len()
}

/// Bytes of a text or of a character with its quotes, which end with the line when one is missing.
fn quoted_length(text: &str, quote: char) -> usize {
    let mut is_escaped = false;
    for (position, letter) in text.char_indices().skip(1) {
        match letter {
            // A line that ends with the escape goes on in the next one.
            _ if is_escaped => is_escaped = false,
            '\n' | '\r' => return position,
            ESCAPE => is_escaped = true,
            letter if letter == quote => return position + quote.len_utf8(),
            _ => {}
        }
    }
    text.len()
}

/// Bytes of a text in which nothing is escaped, or nothing when there is none.
fn raw_text_length(text: &str) -> Option<usize> {
    let marks = text
        .find(|letter| letter != RAW_MARK)
        .filter(|&marks| marks > 0)?;
    let (marks, rest) = text.split_at(marks);
    let inside = rest.strip_prefix(TEXT_QUOTE)?;
    let end = inside.find(&format!("{TEXT_QUOTE}{marks}"));
    let quotes = 2 * TEXT_QUOTE.len_utf8();
    Some(end.map_or(text.len(), |end| end + quotes + 2 * marks.len()))
}

/// Bytes of a number, a point only being in it when a figure follows.
fn number_length(text: &str) -> usize {
    if BASES.iter().any(|base| text.starts_with(base)) {
        return text.find(|letter| !is_in_name(letter)).unwrap_or(text.len());
    }
    let mut letters = text.char_indices().peekable();
    let mut has_point = false;
    while let Some((position, letter)) = letters.next() {
        let next = letters.peek().map(|&(_, letter)| letter);
        let goes_on = match letter {
            '.' if !has_point && next.is_some_and(|next| next.is_ascii_digit()) => {
                has_point = true;
                true
            }
            letter if EXPONENTS.contains(&letter) => {
                if matches!(next, Some('+' | '-')) {
                    letters.next();
                }
                true
            }
            letter => letter.is_ascii_digit() || letter == '_',
        };
        if !goes_on {
            return position;
        }
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(script: &str) -> Vec<(WordKind, &str)> {
        words(script)
            .iter()
            .map(|word| (word.kind, word.text(script)))
            .collect()
    }

    #[test]
    fn each_word_is_what_the_language_makes_of_it() {
        use WordKind::{Comment, Keyword, Name, Number, Symbol, Text};
        let script = "let x_1 = this.size * 1.5; // a \"note\"\nswitch 'a' { }";
        let expected = [
            (Keyword, "let"),
            (Name, "x_1"),
            (Symbol, "="),
            (Keyword, "this"),
            (Symbol, "."),
            (Name, "size"),
            (Symbol, "*"),
            (Number, "1.5"),
            (Symbol, ";"),
            (Comment, "// a \"note\""),
            (Keyword, "switch"),
            (Text, "'a'"),
            (Symbol, "{"),
            (Symbol, "}"),
        ];
        assert_eq!(read(script), expected);
    }

    #[test]
    fn a_number_stops_before_a_range_or_a_function() {
        let numbers = |script| {
            let words = read(script).into_iter();
            let numbers = words.filter(|(kind, _)| *kind == WordKind::Number);
            numbers.map(|(_, text)| text).collect::<Vec<_>>()
        };
        assert_eq!(numbers("0..=16"), ["0", "16"]);
        assert_eq!(numbers("3.abs()"), ["3"]);
        assert_eq!(numbers("1_000 2.5e-3 0xFFee"), ["1_000", "2.5e-3", "0xFFee"]);
    }

    #[test]
    fn an_expression_inside_a_text_has_its_own_words() {
        let script = "`a ${ #{b: 1}.b } c${d}`; e";
        let texts: Vec<_> = read(script)
            .into_iter()
            .filter(|(kind, _)| *kind == WordKind::Text)
            .map(|(_, text)| text)
            .collect();
        assert_eq!(texts, ["`a ", " c", "`"]);
        assert_eq!(read(script).last(), Some(&(WordKind::Name, "e")));
    }

    #[test]
    fn a_text_whose_end_is_missing_stops_with_its_line() {
        assert_eq!(
            read("\"open\nlet"),
            [(WordKind::Text, "\"open"), (WordKind::Keyword, "let")]
        );
        assert_eq!(read("`open\nlet"), [(WordKind::Text, "`open\nlet")]);
        assert_eq!(read("/* a /* b */ c"), [(WordKind::Comment, "/* a /* b */ c")]);
    }

    #[test]
    fn a_raw_text_keeps_its_quotes() {
        let script = "##\"a \"# b\"## #{ c: 1 }";
        assert_eq!(read(script)[0], (WordKind::Text, "##\"a \"# b\"##"));
        assert_eq!(read(script)[1], (WordKind::Symbol, "#"));
    }

    #[test]
    fn letters_of_any_length_are_read() {
        let script = "\"é\\\"日\" + 'ß' // ü";
        let words = read(script);
        assert_eq!(words[0], (WordKind::Text, "\"é\\\"日\""));
        assert_eq!(words[3], (WordKind::Comment, "// ü"));
        assert_eq!(read("é"), [(WordKind::Symbol, "é")]);
    }
}
