use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::form::{FormNames, FormStart};
use capsule_content::layer::{DefinitionKey, removal};
use toml::{Table, Value};

use super::{BenchChange, Workbench};

/// A definition that is about to be made.
#[derive(Debug, Clone, PartialEq)]
pub struct NewDefinition {
    /// The definition, which does not exist yet.
    pub key: DefinitionKey,
    /// The one it is a copy of, if there is one.
    pub base: Option<DefinitionId>,
    /// The name the player gives it, in each language.
    pub names: Table,
}

impl NewDefinition {
    /// What makes the definition, and what the others say of it.
    #[must_use]
    pub fn changes(&self, bench: &Workbench, start: Option<&FormStart>) -> Vec<BenchChange> {
        let number = start.and_then(|start| {
            let taken = &start.number.as_ref()?.taken;
            let table = bench.table(&taken.key(FormNames::of(&self.key.id)).ok()?)?;
            let numbers = table.values().filter_map(Value::as_integer);
            numbers.max().map(|last| last + 1)
        });
        let marks = FormNames {
            number,
            base: self.base.as_ref().map_or("", DefinitionId::as_str),
            ..FormNames::of(&self.key.id)
        };
        let mut table = start.map_or_else(Table::new, |start| {
            if self.base.is_none() {
                return marks.table(&start.values);
            }
            let without = start.copy_without.iter();
            let mut table: Table = without
                .map(|field| (field.clone(), Value::Table(removal())))
                .collect();
            table.extend(marks.table(&start.copy_values));
            table
        });
        if let Some(place) = start.and_then(|start| start.named.as_ref()) {
            place.write(&mut table, Value::Table(self.names.clone()));
        }
        let mut changes = vec![BenchChange::Create {
            key: self.key.clone(),
            base: self.base.clone(),
            table,
        }];
        for companion in start.iter().flat_map(|start| &start.with) {
            let Ok(owner) = companion.to.key(marks) else {
                continue;
            };
            let place = marks.place(&companion.to.at);
            let value = marks.value(&companion.value);
            let there = bench.table(&owner).and_then(|table| place.read(table));
            changes.push(match there.and_then(Value::as_array) {
                Some(items) => BenchChange::Insert {
                    place: place.item(items.len()),
                    key: owner,
                    value,
                },
                None => BenchChange::Set {
                    key: owner,
                    place,
                    value,
                },
            });
        }
        changes
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::DefinitionKind;
    use capsule_content::layer::{Layer, LayerStack, typed_text};

    use super::*;

    fn key(kind: DefinitionKind, id: &str) -> DefinitionKey {
        DefinitionKey {
            kind,
            id: id.parse().expect("a name"),
        }
    }

    #[test]
    fn the_others_speak_of_a_new_definition() {
        let mut game = Layer::new("game".to_owned());
        let definitions = [
            (
                key(DefinitionKind::Borg, "red"),
                "name = { en = 'Red' }\nhealth = 200\npicture = 5",
            ),
            (
                key(DefinitionKind::Table, "borg_list"),
                "red = 7\nrows = [{ borg = 'red' }]",
            ),
        ];
        for (key, text) in definitions {
            let table = toml::from_str(text).expect("a table");
            game.definitions.insert(key, table);
        }
        let mut below = LayerStack::default();
        below.push(game).expect("definitions");
        let mut bench = Workbench::new(below, Layer::new("mine".to_owned())).expect("a mod");
        let start: FormStart = typed_text(
            r#"
            named = "name"
            values = { health = 100 }
            copy_values = { speed = 3 }
            copy_without = ["picture"]
            number = { taken = { kind = "tables", id = "borg_list" } }
            with = [
                { to = { kind = "tables", id = "borg_list", at = "{id}" }, value = "{number}" },
                { to = { kind = "tables", id = "borg_list", at = "rows" }, value = { borg = "{id}" } },
            ]
            "#,
        )
        .expect("a start");
        let mut made = NewDefinition {
            key: key(DefinitionKind::Borg, "blue"),
            base: None,
            names: toml::from_str("en = 'Blue'").expect("names"),
        };
        let changes = made.changes(&bench, Some(&start));
        bench.apply(&changes).expect("a borg");
        let blue = bench.table(&made.key).expect("a borg");
        assert_eq!(blue["health"], Value::Integer(100));
        assert_eq!(blue["name"]["en"].as_str(), Some("Blue"));
        let list = bench
            .table(&key(DefinitionKind::Table, "borg_list"))
            .expect("a list");
        assert_eq!(list["blue"], Value::Integer(8));
        assert_eq!(list["rows"][1]["borg"].as_str(), Some("blue"));

        made.key = key(DefinitionKind::Borg, "copy");
        made.base = Some("red".parse().expect("a name"));
        let changes = made.changes(&bench, Some(&start));
        bench.apply(&changes).expect("a borg");
        let copy = bench.table(&made.key).expect("a borg");
        assert_eq!(copy["health"], Value::Integer(200));
        assert_eq!(copy["speed"], Value::Integer(3));
        assert!(!copy.contains_key("picture"));
    }
}
