use std::collections::BTreeMap;

use capsule_disc::executable::{DolExecutable, DolExecutableError};
use capsule_disc::text::{LETTER_CODE_SIZE, read_letter};
use encoding_rs::SHIFT_JIS;
use unicode_normalization::UnicodeNormalization;

use super::{NameSource, PhraseSource};
use crate::definition::common::LocalisedText;

/// The apostrophe of the texts, and the letter it stands for in the files of texts.
const APOSTROPHE: (char, char) = ('\u{2019}', '\'');

/// Reads the name of a borg in every language of the disc.
pub(super) fn read_name(
    executable: &DolExecutable,
    sources: &BTreeMap<String, NameSource>,
    family: u32,
    variant: u32,
) -> Result<LocalisedText, DolExecutableError> {
    let mut names = BTreeMap::new();
    for (language, source) in sources {
        let Some(family_names) = executable.table_pointer(source.table, family)? else {
            continue;
        };
        if let Some(address) = executable.table_pointer(family_names, variant)? {
            let text = executable.text(address)?;
            names.insert(language.clone(), decode(text, &source.accents));
        }
    }
    Ok(LocalisedText(names))
}

/// Reads a name from tables that have no families, in every language of the disc.
pub(super) fn read_label(
    executable: &DolExecutable,
    sources: &BTreeMap<String, NameSource>,
    position: u32,
) -> Result<LocalisedText, DolExecutableError> {
    let mut names = BTreeMap::new();
    for (language, source) in sources {
        if let Some(address) = executable.table_pointer(source.table, position)? {
            let text = executable.text(address)?;
            names.insert(language.clone(), decode(text, &source.accents));
        }
    }
    Ok(LocalisedText(names))
}

/// Reads the text of a row that no list of the disc holds, in every language.
///
/// The rows a language does not have are empty.
pub(super) fn read_phrase(
    executable: &DolExecutable,
    sources: &BTreeMap<String, PhraseSource>,
    row: usize,
) -> Result<LocalisedText, DolExecutableError> {
    let mut phrases = BTreeMap::new();
    for (language, source) in sources {
        let phrase = match source.places.get(row) {
            Some(address) if source.is_alphabet => letters(executable.text(*address)?),
            Some(address) => decode(executable.text(*address)?, &source.accents),
            None => String::new(),
        };
        phrases.insert(language.clone(), phrase);
    }
    Ok(LocalisedText(phrases))
}

/// Reads a page of letters in every language of the disc, each letter being a single character.
pub(super) fn read_alphabet(
    executable: &DolExecutable,
    sources: &BTreeMap<String, NameSource>,
    position: u32,
) -> Result<LocalisedText, DolExecutableError> {
    let mut pages = BTreeMap::new();
    for (language, source) in sources {
        if let Some(address) = executable.table_pointer(source.table, position)? {
            pages.insert(language.clone(), letters(executable.text(address)?));
        }
    }
    Ok(LocalisedText(pages))
}

/// Reads letters that follow one another, each one being a single character.
fn letters(text: &[u8]) -> String {
    text.chunks(LETTER_CODE_SIZE).map(read_letter).collect()
}

/// Turns full-width Shift-JIS into ordinary letters and puts accents on them.
fn decode(text: &[u8], accents: &BTreeMap<char, char>) -> String {
    let (text, _, _) = SHIFT_JIS.decode(text);
    let mut decoded = String::with_capacity(text.len());
    let mut accent = None;
    for character in text.nfkc() {
        if let Some(sign) = accents.get(&character) {
            accent = Some(*sign);
            continue;
        }
        let is_apostrophe = character == APOSTROPHE.0;
        decoded.push(if is_apostrophe { APOSTROPHE.1 } else { character });
        decoded.extend(accent.take());
    }
    decoded.nfc().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_width_letters_become_ordinary_ones() {
        let (text, _, _) = SHIFT_JIS.encode("ＮＩＮＪＡ　Ⅱ");
        assert_eq!(decode(&text, &BTreeMap::new()), "NINJA II");
    }

    #[test]
    fn apostrophes_are_the_letters_of_the_files_of_texts() {
        let (text, _, _) = SHIFT_JIS.encode("ｙｏｕ’ｖｅ");
        assert_eq!(decode(&text, &BTreeMap::new()), "you've");
    }

    #[test]
    fn letters_that_follow_one_another_stay_single_characters() {
        let (text, _, _) = SHIFT_JIS.encode("Ａガ　１");
        assert_eq!(letters(&text), "Aガ\u{3000}1");
        assert_eq!(letters(b"'eoe!C"), "éœÇ");
    }

    #[test]
    fn signs_before_letters_become_accents() {
        let accents = BTreeMap::from([('\'', '\u{301}'), ('!', '\u{327}')]);
        assert_eq!(decode(b"'EP'EE", &accents), "ÉPÉE");
        assert_eq!(decode(b"TRON!CON", &accents), "TRONÇON");
    }
}
