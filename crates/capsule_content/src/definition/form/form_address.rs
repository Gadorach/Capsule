use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use crate::definition::DefinitionKind;
use crate::definition::common::{DefinitionId, InvalidDefinitionId};
use crate::layer::DefinitionKey;
use crate::place::{FieldPlace, FieldStep};

/// What stands for the name of the definition that is shown.
const ID: &str = "{id}";
/// What stands for the name of the part of the definition that the player looks at.
const PART: &str = "{part}";
/// What stands for the position of the item of this part that the player looks at.
const ITEM: &str = "{item}";
/// What stands for the name under which this item is, where the names are free.
const ENTRY: &str = "{entry}";
/// What stands for the name of the definition that a new one is a copy of.
const BASE: &str = "{base}";
/// What stands for the number that a new definition gets.
const NUMBER: &str = "{number}";

/// A definition that a form speaks of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormOwner {
    /// Its kind.
    pub kind: DefinitionKind,
    /// Its name, in which `{id}` stands for the one of the definition that is shown.
    pub id: String,
}

/// A place of a definition that a form speaks of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormAddress {
    /// The kind of the definition.
    pub kind: DefinitionKind,
    /// Its name, in which `{id}` stands for the one of the definition that is shown.
    pub id: String,
    /// The place, in which `{id}` stands for the same name.
    pub at: FieldPlace,
}

/// What the marks of a form stand for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormNames<'a> {
    /// The name of the definition that is shown.
    pub id: &'a DefinitionId,
    /// The name of the part of the definition that the player looks at, or nothing.
    pub part: &'a str,
    /// The position of the item of this part that the player looks at.
    pub item: i64,
    /// The name under which this item is, where the names are free, or nothing.
    pub entry: &'a str,
    /// The name of the definition that a new one is a copy of, or nothing.
    pub base: &'a str,
    /// The number that a new definition gets, if it gets one.
    pub number: Option<i64>,
}

impl FormOwner {
    /// The definition, once the marks are replaced.
    ///
    /// # Errors
    /// Fails when this makes a name that no definition can have.
    pub fn key(&self, names: FormNames) -> Result<DefinitionKey, InvalidDefinitionId> {
        Ok(DefinitionKey {
            kind: self.kind,
            id: names.text(&self.id).parse()?,
        })
    }
}

impl FormAddress {
    /// The definition, once the marks are replaced.
    ///
    /// # Errors
    /// Fails when this makes a name that no definition can have.
    pub fn key(&self, names: FormNames) -> Result<DefinitionKey, InvalidDefinitionId> {
        Ok(DefinitionKey {
            kind: self.kind,
            id: names.text(&self.id).parse()?,
        })
    }
}

impl<'a> FormNames<'a> {
    /// Speaks of a definition as a whole, which gets no number.
    #[must_use]
    pub const fn of(id: &'a DefinitionId) -> Self {
        Self {
            id,
            part: "",
            item: 0,
            entry: "",
            base: "",
            number: None,
        }
    }

    /// A text without any mark.
    #[must_use]
    pub fn text(self, text: &str) -> String {
        let text = text.replace(ID, self.id.as_str()).replace(PART, self.part);
        text.replace(ENTRY, self.entry).replace(BASE, self.base)
    }

    /// A place without any mark.
    #[must_use]
    pub fn place(self, place: &FieldPlace) -> FieldPlace {
        let steps = place.0.iter().map(|step| match step {
            FieldStep::Field(name) => FieldStep::Field(self.text(name)),
            FieldStep::Item(position) => FieldStep::Item(*position),
        });
        FieldPlace(steps.collect())
    }

    /// A value without any mark, a text that is only the mark of a number becoming this number.
    #[must_use]
    pub fn value(self, value: &Value) -> Value {
        match (value, self.number) {
            (Value::String(text), Some(number)) if text == NUMBER => Value::Integer(number),
            (Value::String(text), _) if text == ITEM => Value::Integer(self.item),
            (Value::String(text), _) => Value::String(self.text(text)),
            (Value::Array(items), _) => Value::Array(items.iter().map(|item| self.value(item)).collect()),
            (Value::Table(table), _) => Value::Table(self.table(table)),
            (value, _) => value.clone(),
        }
    }

    /// A table without any mark, neither in its values nor in the names of its fields.
    #[must_use]
    pub fn table(self, table: &Table) -> Table {
        let fields = table.iter();
        fields
            .map(|(name, value)| (self.text(name), self.value(value)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marks_are_replaced_everywhere() {
        let id = "g_blue".parse().expect("a name");
        let names = FormNames {
            number: Some(208),
            part: "before",
            item: 3,
            entry: "12",
            base: "g_red",
            ..FormNames::of(&id)
        };
        assert_eq!(names.text("{part} {id} {entry} {base}"), "before g_blue 12 g_red");
        assert_eq!(names.value(&Value::from("{item}")), Value::Integer(3));
        let table: Table = toml::from_str(
            "rows = [{ borg = '{id}' }]\n'{id}' = '{number}'\nscene = 'head_{id}'\nspeed = 1.5",
        )
        .expect("a table");
        let expected: Table =
            toml::from_str("rows = [{ borg = 'g_blue' }]\ng_blue = 208\nscene = 'head_g_blue'\nspeed = 1.5")
                .expect("a table");
        assert_eq!(names.table(&table), expected);
        let address: FormAddress =
            toml::from_str("kind = 'tables'\nid = 'recipes'\nat = '{id}.points[2]'").expect("an address");
        assert_eq!(names.place(&address.at).to_string(), "g_blue.points[2]");
        assert_eq!(address.key(names).expect("a name").to_string(), "tables/recipes");
        assert!(toml::from_str::<FormAddress>("kind = 'nothing'\nid = 'a'\nat = 'b'").is_err());
    }
}
