use std::collections::BTreeMap;

use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};
use capsule_disc::text::{LETTER_CODE_SIZE, read_letter};
use serde::Deserialize;

use crate::definition::common::LocalisedText;

/// Bytes of the record of a page.
const PAGE_SIZE: u32 = 8;
/// Place of the number of columns in the record of a page.
const COLUMNS_AT: u32 = 2;
/// Place of the address of the letters in the record of a page.
const LETTERS_AT: u32 = 4;
/// Bytes of a letter.
const LETTER_SIZE: u32 = LETTER_CODE_SIZE as u32;

/// Where the pages of letters a player writes with are, each one being a grid of a known size.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LetterGridSource {
    /// Number of pages.
    pub pages: u32,
    /// The record of the first page in each language, the others being after it.
    pub languages: BTreeMap<String, Address>,
}

impl LetterGridSource {
    /// The letters of each row, those of the first page coming first.
    ///
    /// The rows a language does not have are missing from their text.
    pub(super) fn read(&self, executable: &DolExecutable) -> Result<Vec<LocalisedText>, DolExecutableError> {
        let mut rows = Vec::<LocalisedText>::new();
        for (language, first) in &self.languages {
            let mut position = 0;
            for page in 0..self.pages {
                for row in read_page(executable, first.offset(page * PAGE_SIZE))? {
                    if position == rows.len() {
                        rows.push(LocalisedText::default());
                    }
                    rows[position].0.insert(language.clone(), row);
                    position += 1;
                }
            }
        }
        Ok(rows)
    }
}

/// Reads the rows of a page.
fn read_page(executable: &DolExecutable, page: Address) -> Result<Vec<String>, DolExecutableError> {
    let rows = u32::from(executable.u16(page)?);
    let columns = u32::from(executable.u16(page.offset(COLUMNS_AT))?);
    let Some(letters) = executable.pointer(page.offset(LETTERS_AT))? else {
        return Ok(Vec::new());
    };
    (0..rows)
        .map(|row| {
            let first = letters.offset(row * columns * LETTER_SIZE);
            let row = executable.slice(first, columns as usize * LETTER_CODE_SIZE)?;
            Ok(row.data().chunks(LETTER_CODE_SIZE).map(read_letter).collect())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two pages, the first one having two rows and the second one a single row.
    #[test]
    fn the_rows_of_every_page_follow_one_another() {
        let pages = Address(0x8000_0000);
        let letters = Address(0x8000_0100);
        let mut records = Vec::new();
        for (rows, columns, first) in [(2_u16, 2_u16, letters), (1, 2, letters.offset(8))] {
            records.extend(rows.to_be_bytes());
            records.extend(columns.to_be_bytes());
            records.extend(first.0.to_be_bytes());
        }
        let executable = DolExecutable::new([(pages, records), (letters, b"!C'E O U'A!b".to_vec())]);
        let source = LetterGridSource {
            pages: 2,
            languages: BTreeMap::from([("fr".to_owned(), pages)]),
        };
        let rows = source.read(&executable).expect("the letters are there");
        let rows: Vec<_> = rows.iter().map(|row| row.0["fr"].as_str()).collect();
        assert_eq!(rows, ["ÇÉ", " O U", "Áß"]);
    }
}
