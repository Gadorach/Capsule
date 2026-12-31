use serde::{Deserialize, Serialize};
use toml::Value;

use crate::place::FieldPlace;

/// What stands for the name of the file.
const FILE: &str = "{file}";

/// A file that the player can bring where a field names one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormFile {
    /// What the file has.
    pub sort: FileSort,
    /// What the field gets, in which `{file}` stands for the name of the file.
    #[serde(default = "name_alone")]
    pub value: Value,
}

/// What a file has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileSort {
    /// Something to hear.
    Sound,
    /// A picture.
    Picture,
    /// A model.
    Model,
}

impl FormFile {
    /// What the field gets for the file of a name.
    #[must_use]
    pub fn naming(&self, name: &str) -> Value {
        named(&self.value, name)
    }

    /// Where the name of the file is in what the field has.
    #[must_use]
    pub fn place(&self) -> FieldPlace {
        place_in(&self.value).unwrap_or_default()
    }
}

fn name_alone() -> Value {
    Value::String(FILE.to_owned())
}

/// A value once the name of a file is known.
fn named(value: &Value, name: &str) -> Value {
    match value {
        Value::String(text) => Value::String(text.replace(FILE, name)),
        Value::Table(table) => {
            let fields = table.iter();
            Value::Table(
                fields
                    .map(|(field, value)| (field.clone(), named(value, name)))
                    .collect(),
            )
        }
        value => value.clone(),
    }
}

/// Where a value has the name of the file, if it has it.
fn place_in(value: &Value) -> Option<FieldPlace> {
    match value {
        Value::String(text) => (text == FILE).then(FieldPlace::default),
        Value::Table(table) => table.iter().find_map(|(field, value)| {
            let inside = place_in(value)?.0;
            let mut steps = FieldPlace::default().field(field).0;
            steps.extend(inside);
            Some(FieldPlace(steps))
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layer::typed_text;

    #[test]
    fn a_file_alone_is_its_name() {
        let file: FormFile = typed_text("sort = 'sound'").expect("a file");
        assert_eq!(file.naming("musics/mine.ogg"), Value::from("musics/mine.ogg"));
        assert_eq!(file.place(), FieldPlace::default());
    }

    #[test]
    fn a_file_can_be_inside_what_tells_how_it_is_shown() {
        let file: FormFile = typed_text(
            "sort = 'picture'\nvalue = { piece = 3, picture = { scene = { file = '{file}' }, piece = 0 } }",
        )
        .expect("a file");
        assert_eq!(file.place().to_string(), "picture.scene.file");
        let value = file.naming("me.png");
        assert_eq!(value["picture"]["scene"]["file"].as_str(), Some("me.png"));
        assert_eq!(value["piece"], Value::Integer(3));
    }
}
