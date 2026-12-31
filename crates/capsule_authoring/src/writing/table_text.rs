use toml::Table;
use toml_edit::{DocumentMut, TomlError};

use super::document_update::update;

/// A text that says what a table has, kept as somebody has written it wherever it says it already.
///
/// # Errors
/// Fails when the text is not a table.
pub fn table_text(written: &str, table: &Table) -> Result<String, TomlError> {
    let mut document = written.parse::<DocumentMut>()?;
    let said = toml_edit::de::from_document::<Table>(document.clone())?;
    update(document.as_table_mut(), &said, table);
    Ok(document.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_somebody_has_written_stays_around_what_changes() {
        let written = "\
# The gear of the title.
screen = \"title\"

[pieces.gear]
place = [1, 2, 3] # on the left
hidden = true
";
        let mut table = toml::from_str::<Table>(written).expect("a table");
        assert_eq!(table_text(written, &table).as_deref(), Ok(written));
        let gear = table["pieces"]["gear"].as_table_mut().expect("the gear");
        gear.insert("place".to_owned(), vec![1.5_f32, 2.25, 3.0].into());
        gear.remove("hidden");
        gear.insert("size".to_owned(), 0.1_f32.into());
        let wanted = "\
# The gear of the title.
screen = \"title\"

[pieces.gear]
place = [1.5, 2.25, 3.0] # on the left
size = 0.1
";
        assert_eq!(table_text(written, &table).as_deref(), Ok(wanted));
    }

    #[test]
    fn a_text_that_is_no_table_is_refused() {
        assert!(table_text("place = ", &Table::new()).is_err());
    }
}
