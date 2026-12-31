use std::sync::Arc;

use capsule_disc::bytes::ByteView;
use capsule_disc::text::{LETTER_CODE_SIZE, plain_letter, read_letter};
use unicode_normalization::UnicodeNormalization;
use wana_kana::{ConvertJapanese, IsJapaneseChar};

use super::letter_scene::letter_scene;
use super::{TextMark, TextToken};
use crate::DecodeError;
use crate::scene::SceneFile;
use crate::source::{Decode, SourceFile};
use crate::texture::PictureFile;

/// The file is made of pages of this size.
const PAGE: usize = 0x800;
const PAGE_COUNT: usize = 0x04;
/// Page of the texts; the picture of the letters follows the last one.
const TEXTS: usize = PAGE;
const LETTERS: usize = TEXTS + 0x08;
const POINTER_SIZE: usize = 4;
const TOKEN_SIZE: usize = 2;
const LIST_END: u32 = u32::MAX;
/// Size of what comes before the tokens of a text.
const TEXT_HEAD: usize = 0x06;

/// The space that takes the place of a wide letter.
const WIDE_SPACE: char = '\u{3000}';

const LAST_LETTER: u16 = 0x0fff;
const LINE: u16 = 0x1000;
const END: u16 = 0x1001;
const HALF_SPACE: u16 = 0xfffd;
const SPACE: u16 = 0xfffe;
const NO_COLOUR: u16 = 0xffff;
const FIRST_VARIABLE: u16 = 0x8000;
const SECOND_VARIABLE: u16 = 0x8001;
const COLOUR: u16 = 0x8002;
const NUMBERED_VARIABLE: u16 = 0x8003;
/// Number of the first variable that is given by its number.
const NUMBERED_VARIABLES: usize = 2;

/// The texts of a file, in groups, with the letters they are drawn with.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextFile {
    /// What each letter stands for, a letter and its accent being a single character when there is one.
    pub letters: Vec<String>,
    /// The texts of each group.
    pub groups: Vec<Vec<Vec<TextToken>>>,
    /// A piece for each letter.
    pub scene: Arc<SceneFile>,
}

impl Decode for TextFile {
    fn decode(file: &SourceFile<'_>) -> Result<Self, DecodeError> {
        let data = ByteView::new(file.content);
        let picture_page = TEXTS + data.u32(PAGE_COUNT)? as usize * PAGE;
        let pictures = PictureFile::decode(data.tail(picture_page)?.data())?.pictures;
        let picture = pictures.into_iter().next().ok_or(DecodeError::MissingLetters)?;

        let mut letters = Vec::new();
        loop {
            let code = data.slice(LETTERS + letters.len() * LETTER_CODE_SIZE, LETTER_CODE_SIZE)?;
            if code[0] == 0 {
                break;
            }
            letters.push(read_letter(code));
        }
        let texts = data.tail(TEXTS)?;
        let groups = pointers(texts, texts.u32(0)? as usize)?
            .into_iter()
            .map(|group| {
                let entries = pointers(texts, group)?.into_iter();
                entries.map(|text| tokens(texts, text + TEXT_HEAD)).collect()
            })
            .collect::<Result<_, DecodeError>>()?;
        Ok(Self {
            scene: Arc::new(letter_scene(&picture, letters.len())?),
            letters,
            groups,
        })
    }
}

impl TextFile {
    /// What a text says, with the marks of its colours and of what the game puts there.
    #[must_use]
    pub fn read(&self, tokens: &[TextToken]) -> String {
        let mut said = String::new();
        for token in tokens {
            match token {
                TextToken::Letter(letter) => {
                    said.push_str(self.letters.get(*letter).map_or("", String::as_str));
                }
                TextToken::Space | TextToken::HalfSpace => said.push(' '),
                TextToken::Line => said.push('\n'),
                TextToken::Variable(number) => said.push_str(&TextMark::Variable(*number).to_string()),
                TextToken::Colour(colour) => said.push_str(&TextMark::Colour(*colour).to_string()),
            }
        }
        said
    }

    /// What to draw to write something with the letters of the file, some of which can be marks.
    ///
    /// The wide letters stand for the plain ones.
    /// An accented letter it does not have loses its accent, and Japanese syllables it does not have are spelt with Latin letters.
    /// The other signs it does not have are left out.
    #[must_use]
    pub fn write(&self, written: &str) -> Vec<TextToken> {
        let mut tokens = Vec::new();
        let written: String = written.nfc().map(plain_letter).collect();
        let mut rest = written.as_str();
        while let Some(next) = rest.chars().next() {
            if let Some((mark, length)) = TextMark::first(rest) {
                tokens.push(match mark {
                    TextMark::Colour(colour) => TextToken::Colour(colour),
                    TextMark::Variable(number) => TextToken::Variable(number),
                });
                rest = &rest[length..];
                continue;
            }
            let longest = self
                .letters
                .iter()
                .enumerate()
                .filter(|(_, letter)| !letter.is_empty() && rest.starts_with(letter.as_str()))
                .max_by_key(|(_, letter)| letter.len());
            if longest.is_none() && next.is_kana() {
                let end = rest.find(|letter: char| !letter.is_kana());
                let (syllables, after) = rest.split_at(end.unwrap_or(rest.len()));
                let spelt = syllables.to_romaji();
                tokens.extend(spelt.chars().filter_map(|letter| self.letter(letter)));
                rest = after;
                continue;
            }
            let (token, length) = match (next, longest) {
                (' ' | WIDE_SPACE, _) => (Some(TextToken::Space), next.len_utf8()),
                ('\n', _) => (Some(TextToken::Line), next.len_utf8()),
                (_, Some((position, letter))) => (Some(TextToken::Letter(position)), letter.len()),
                (_, None) => (self.without_accent(next), next.len_utf8()),
            };
            tokens.extend(token);
            rest = &rest[length..];
        }
        tokens
    }

    fn without_accent(&self, letter: char) -> Option<TextToken> {
        let plain = letter.nfd().next().filter(|&plain| plain != letter)?;
        self.letter(plain)
    }

    /// The letter of the file that is a single character, if it has it.
    fn letter(&self, letter: char) -> Option<TextToken> {
        let position = self.letters.iter().position(|own| own.chars().eq([letter]));
        position.map(TextToken::Letter)
    }
}

/// Reads positions up to the end of their list.
fn pointers(data: ByteView, start: usize) -> Result<Vec<usize>, DecodeError> {
    let mut found = Vec::new();
    loop {
        let pointer = data.u32(start + found.len() * POINTER_SIZE)?;
        if pointer == LIST_END {
            return Ok(found);
        }
        found.push(pointer as usize);
    }
}

fn tokens(data: ByteView, start: usize) -> Result<Vec<TextToken>, DecodeError> {
    let mut found = Vec::new();
    let mut position = start;
    let mut next = || {
        let token = data.u16(position);
        position += TOKEN_SIZE;
        token
    };
    loop {
        found.push(match next()? {
            END => return Ok(found),
            LINE => TextToken::Line,
            SPACE => TextToken::Space,
            HALF_SPACE => TextToken::HalfSpace,
            FIRST_VARIABLE => TextToken::Variable(0),
            SECOND_VARIABLE => TextToken::Variable(1),
            COLOUR => TextToken::Colour(
                Some(next()?)
                    .filter(|&colour| colour != NO_COLOUR)
                    .map(usize::from),
            ),
            NUMBERED_VARIABLE => TextToken::Variable(NUMBERED_VARIABLES + usize::from(next()?)),
            letter if letter <= LAST_LETTER => TextToken::Letter(letter.into()),
            _ => continue,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_written_with_the_longest_letters() {
        let file = TextFile {
            letters: ["e", "\u{e9}", "a"].map(str::to_owned).into(),
            ..TextFile::default()
        };
        let expected = [
            TextToken::Letter(2),
            TextToken::Space,
            TextToken::Letter(1),
            TextToken::Letter(0),
        ];
        assert_eq!(file.write("a e\u{0301}?e"), expected);
        assert_eq!(file.write("a\u{3000}e\u{0301}e"), expected);
        // The wide letters are those of the file, whose names are the plain ones.
        assert_eq!(
            file.write("\u{ff41}\u{ff45}"),
            [TextToken::Letter(2), TextToken::Letter(0)]
        );
    }

    #[test]
    fn a_text_is_read_as_it_was_written() {
        let file = TextFile {
            letters: ["e", "\u{e9}", "a"].map(str::to_owned).into(),
            ..TextFile::default()
        };
        let tokens = [
            TextToken::Colour(Some(1)),
            TextToken::Variable(0),
            TextToken::HalfSpace,
            TextToken::Letter(1),
            TextToken::Line,
            TextToken::Letter(9),
        ];
        assert_eq!(file.read(&tokens), "{colour 1}{0} \u{e9}\n");
        let marked = [
            TextToken::Colour(Some(1)),
            TextToken::Variable(0),
            TextToken::Colour(None),
            TextToken::Letter(2),
            TextToken::Line,
        ];
        assert_eq!(file.write(&file.read(&marked)), marked);
        assert_eq!(file.read(&file.write("a \u{e9}\ne")), "a \u{e9}\ne");
    }

    #[test]
    fn a_letter_loses_the_accent_the_file_does_not_have() {
        let file = TextFile {
            letters: ["e", "a"].map(str::to_owned).into(),
            ..TextFile::default()
        };
        let expected = [TextToken::Letter(1), TextToken::Letter(0)];
        assert_eq!(file.write("\u{e0}\u{ea}\u{f1}"), expected);
    }

    #[test]
    fn japanese_syllables_the_file_does_not_have_are_spelt() {
        let file = |letters: &[&str]| TextFile {
            letters: letters.iter().copied().map(str::to_owned).collect(),
            ..TextFile::default()
        };
        let latin = file(&["a", "k", "y", "o", "s", "u"]);
        let written = "\u{304d}\u{3087}a \u{30ab}\u{30b9}";
        assert_eq!(latin.read(&latin.write(written)), "kyoa kasu");
        let japanese = file(&["a", "\u{304d}", "\u{3087}", "\u{30ab}", "\u{30b9}"]);
        assert_eq!(japanese.read(&japanese.write(written)), written);
    }

    #[test]
    fn a_text_ends_at_its_mark() {
        let codes = [
            3,
            SPACE,
            COLOUR,
            21,
            4,
            COLOUR,
            NO_COLOUR,
            NUMBERED_VARIABLE,
            1,
            LINE,
            END,
            5,
        ];
        let data: Vec<u8> = codes.iter().flat_map(|code: &u16| code.to_be_bytes()).collect();
        let read = tokens(ByteView::new(&data), 0).expect("a valid text");
        let expected = [
            TextToken::Letter(3),
            TextToken::Space,
            TextToken::Colour(Some(21)),
            TextToken::Letter(4),
            TextToken::Colour(None),
            TextToken::Variable(3),
            TextToken::Line,
        ];
        assert_eq!(read, expected);
    }
}
