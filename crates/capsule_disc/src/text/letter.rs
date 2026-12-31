use encoding_rs::SHIFT_JIS;
use unicode_normalization::UnicodeNormalization;

/// Bytes a letter takes on the disc.
pub const LETTER_CODE_SIZE: usize = 2;

/// First of the wide forms of the plain letters.
const FIRST_WIDE: u32 = 0xff01;
const LAST_WIDE: u32 = 0xff5e;
/// Distance between a wide form and its plain letter.
const WIDE_SHIFT: u32 = 0xfee0;

/// Accents written as a sign before the letter.
const ACCENTS: [(char, char); 4] = [
    ('\'', '\u{0301}'),
    ('`', '\u{0300}'),
    ('^', '\u{0302}'),
    ('"', '\u{0308}'),
];

/// Letters written as two others.
const PAIRS: [(&str, &str); 12] = [
    ("!N", "Ñ"),
    ("!n", "ñ"),
    ("!C", "Ç"),
    ("!c", "ç"),
    ("!b", "ß"),
    ("!?", "¿"),
    ("!!", "¡"),
    ("AE", "Æ"),
    ("ae", "æ"),
    ("OE", "Œ"),
    ("oe", "œ"),
    ("’", "'"),
];

/// What a letter of the game stands for, a letter and its accent being a single character when there is one.
#[must_use]
pub fn read_letter(code: &[u8]) -> String {
    let (written, _) = SHIFT_JIS.decode_without_bom_handling(code);
    if let Some((_, letter)) = PAIRS.iter().find(|(pair, _)| *pair == written) {
        return (*letter).to_owned();
    }
    let mut signs = written.chars();
    if let (Some(sign), Some(letter), None) = (signs.next(), signs.next(), signs.next())
        && let Some((_, accent)) = ACCENTS.iter().find(|(written, _)| *written == sign)
    {
        return [letter, *accent].into_iter().nfc().collect();
    }
    written.chars().map(plain_letter).collect()
}

/// The plain letter of a wide one, or the letter itself.
#[must_use]
pub fn plain_letter(letter: char) -> char {
    let code = u32::from(letter);
    if (FIRST_WIDE..=LAST_WIDE).contains(&code) {
        char::from_u32(code - WIDE_SHIFT).unwrap_or(letter)
    } else {
        letter
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_and_accented_letters_become_plain_ones() {
        assert_eq!(read_letter(&[0x82, 0x60]), "A");
        assert_eq!(read_letter(b"'e"), "\u{e9}");
        assert_eq!(read_letter(b"oe"), "œ");
    }
}
