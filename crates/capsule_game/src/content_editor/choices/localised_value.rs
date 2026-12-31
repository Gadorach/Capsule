use toml::Value;

/// Letters of the code of a language.
const CODE_LETTERS: usize = 2;

/// Whether a value is a text in several languages.
pub fn is_localised(value: &Value) -> bool {
    value
        .as_table()
        .is_some_and(|table| is_text_of(table.keys()) && table.values().all(Value::is_str))
}

/// Whether the names of some fields are those of languages.
pub fn is_text_of<'a>(names: impl Iterator<Item = &'a String>) -> bool {
    let is_code =
        |code: &String| code.len() == CODE_LETTERS && code.bytes().all(|letter| letter.is_ascii_lowercase());
    let mut names = names.peekable();
    names.peek().is_some() && names.all(is_code)
}

#[cfg(test)]
mod tests {
    use capsule_content::layer::typed_text;
    use toml::Table;

    use super::*;

    #[test]
    fn a_text_only_has_languages() {
        let table: Table =
            typed_text("name = { en = 'Red', fr = 'Rouge' }\nplan = { borg = 'pl0000' }\nempty = {}")
                .expect("a table");
        assert!(is_localised(&table["name"]));
        assert!(!is_localised(&table["plan"]));
        assert!(!is_localised(&table["empty"]));
    }
}
