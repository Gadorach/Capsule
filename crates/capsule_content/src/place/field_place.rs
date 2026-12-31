use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use super::{FieldStep, PlaceError};

const FIELD_START: char = '.';
const ITEM_START: char = '[';
const ITEM_END: char = ']';

/// Where a value is in a definition, such as `before[2].text`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct FieldPlace(pub Vec<FieldStep>);

impl FieldPlace {
    /// The place of a field of what is there.
    #[must_use]
    pub fn field(&self, name: &str) -> Self {
        self.then(FieldStep::Field(name.to_owned()))
    }

    /// The place of an item of what is there.
    #[must_use]
    pub fn item(&self, position: usize) -> Self {
        self.then(FieldStep::Item(position))
    }

    /// The place of another field of the table that has this one.
    #[must_use]
    pub fn beside(&self, name: &str) -> Self {
        let around = self.0.split_last().map_or(&[][..], |(_, around)| around);
        Self(around.to_vec()).field(name)
    }

    fn then(&self, step: FieldStep) -> Self {
        Self(self.0.iter().cloned().chain([step]).collect())
    }

    /// The first field, which is one of the definition itself.
    #[must_use]
    pub fn first_field(&self) -> Option<&str> {
        match self.0.first()? {
            FieldStep::Field(name) => Some(name),
            FieldStep::Item(_) => None,
        }
    }

    /// The value there.
    #[must_use]
    pub fn read<'a>(&self, table: &'a Table) -> Option<&'a Value> {
        let (first, rest) = self.0.split_first()?;
        let FieldStep::Field(name) = first else {
            return None;
        };
        rest.iter().try_fold(table.get(name)?, |value, step| match step {
            FieldStep::Field(name) => value.as_table()?.get(name),
            FieldStep::Item(position) => value.as_array()?.get(*position),
        })
    }

    /// Puts a value there, with the tables on the way to it that are missing.
    ///
    /// Tells whether the place can exist: an item can only follow the last one of its list.
    pub fn write(&self, table: &mut Table, value: Value) -> bool {
        let Some((FieldStep::Field(name), rest)) = self.0.split_first() else {
            return false;
        };
        let Some((last, way)) = rest.split_last() else {
            table.insert(name.clone(), value);
            return true;
        };
        let start = way.first().unwrap_or(last);
        let mut place = table.entry(name.clone()).or_insert_with(|| before(start));
        for (step, next) in way.iter().zip(rest.iter().skip(1)) {
            let Some(found) = enter(place, step, before(next)) else {
                return false;
            };
            place = found;
        }
        enter(place, last, value.clone()).is_some_and(|found| {
            *found = value;
            true
        })
    }

    /// Takes the value there away, the items after it coming nearer.
    pub fn take(&self, table: &mut Table) -> Option<Value> {
        let (last, way) = self.0.split_last()?;
        if way.is_empty() {
            return match last {
                FieldStep::Field(name) => table.remove(name),
                FieldStep::Item(_) => None,
            };
        }
        let parent = Self(way.to_vec());
        match (parent.read_mut(table)?, last) {
            (Value::Table(table), FieldStep::Field(name)) => table.remove(name),
            (Value::Array(items), FieldStep::Item(position)) => {
                (*position < items.len()).then(|| items.remove(*position))
            }
            _ => None,
        }
    }

    /// The value there, to change it.
    pub fn read_mut<'a>(&self, table: &'a mut Table) -> Option<&'a mut Value> {
        let (first, rest) = self.0.split_first()?;
        let FieldStep::Field(name) = first else {
            return None;
        };
        rest.iter()
            .try_fold(table.get_mut(name)?, |value, step| match step {
                FieldStep::Field(name) => value.as_table_mut()?.get_mut(name),
                FieldStep::Item(position) => value.as_array_mut()?.get_mut(*position),
            })
    }
}

/// Something empty that a step can start from.
fn before(step: &FieldStep) -> Value {
    match step {
        FieldStep::Field(_) => Value::Table(Table::new()),
        FieldStep::Item(_) => Value::Array(Vec::new()),
    }
}

/// What a step leads to, `new` being put there when there is nothing.
fn enter<'a>(value: &'a mut Value, step: &FieldStep, new: Value) -> Option<&'a mut Value> {
    match (value, step) {
        (Value::Table(table), FieldStep::Field(name)) => Some(table.entry(name.clone()).or_insert(new)),
        (Value::Array(items), FieldStep::Item(position)) => {
            if *position == items.len() {
                items.push(new);
            }
            items.get_mut(*position)
        }
        _ => None,
    }
}

impl fmt::Display for FieldPlace {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, step) in self.0.iter().enumerate() {
            match step {
                FieldStep::Field(name) if index == 0 => formatter.write_str(name)?,
                FieldStep::Field(name) => write!(formatter, "{FIELD_START}{name}")?,
                FieldStep::Item(position) => write!(formatter, "{ITEM_START}{position}{ITEM_END}")?,
            }
        }
        Ok(())
    }
}

impl TryFrom<String> for FieldPlace {
    type Error = PlaceError;

    fn try_from(text: String) -> Result<Self, PlaceError> {
        text.parse()
    }
}

impl From<FieldPlace> for String {
    fn from(place: FieldPlace) -> Self {
        place.to_string()
    }
}

impl FromStr for FieldPlace {
    type Err = PlaceError;

    fn from_str(text: &str) -> Result<Self, PlaceError> {
        let invalid = || PlaceError {
            text: text.to_owned(),
        };
        let mut steps = Vec::new();
        for field in text.split(FIELD_START) {
            let mut parts = field.split(ITEM_START);
            let name = parts.next().filter(|name| !name.is_empty()).ok_or_else(invalid)?;
            steps.push(FieldStep::Field(name.to_owned()));
            for item in parts {
                let position = item.strip_suffix(ITEM_END).and_then(|item| item.parse().ok());
                steps.push(FieldStep::Item(position.ok_or_else(invalid)?));
            }
        }
        Ok(Self(steps))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(text: &str) -> FieldPlace {
        text.parse().expect("a place")
    }

    fn table(text: &str) -> Table {
        toml::from_str(text).expect("a table")
    }

    #[test]
    fn a_place_is_the_same_once_read_back() {
        for text in [
            "name",
            "before[2].text",
            "wells[0][3]",
            "sheet.attack_names[1].fr",
        ] {
            assert_eq!(place(text).to_string(), text);
        }
        for text in ["", ".name", "before[x]", "before[1", "a..b"] {
            assert!(text.parse::<FieldPlace>().is_err(), "{text}");
        }
    }

    #[test]
    fn a_value_is_read_where_it_is() {
        let table = table("name = 'a'\nsteps = [{ act = 'say' }, { act = 'hide', seat = 2 }]");
        assert_eq!(place("steps[1].seat").read(&table), Some(&Value::Integer(2)));
        assert_eq!(place("steps[2].seat").read(&table), None);
        assert_eq!(place("name.length").read(&table), None);
        assert_eq!(FieldPlace::default().read(&table), None);
    }

    #[test]
    fn a_field_has_others_beside_it() {
        assert_eq!(place("layers[1].file").beside("bank"), place("layers[1].bank"));
        assert_eq!(place("file").beside("bank"), place("bank"));
    }

    #[test]
    fn what_is_missing_on_the_way_is_made() {
        let mut written = Table::new();
        assert!(place("sheet.names[0].fr").write(&mut written, "un".into()));
        assert!(place("sheet.names[1].fr").write(&mut written, "deux".into()));
        assert!(place("sheet.names[0].fr").write(&mut written, "zéro".into()));
        assert_eq!(
            written,
            table("sheet = { names = [{ fr = 'zéro' }, { fr = 'deux' }] }")
        );
        // Nothing can come after an item that is not there.
        assert!(!place("sheet.names[5]").write(&mut written, "six".into()));
        assert!(!place("sheet.names.fr").write(&mut written, "un".into()));
    }

    #[test]
    fn an_item_that_goes_away_leaves_no_hole() {
        let mut changed = table("squads = [['a', 'b', 'c'], ['d']]\nname = 'e'");
        assert_eq!(place("squads[0][1]").take(&mut changed), Some("b".into()));
        assert_eq!(place("squads[0][7]").take(&mut changed), None);
        assert_eq!(place("name").take(&mut changed), Some("e".into()));
        assert_eq!(changed, table("squads = [['a', 'c'], ['d']]"));
    }
}
