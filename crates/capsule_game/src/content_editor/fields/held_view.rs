use capsule_authoring::bench::BenchChange;
use capsule_content::place::FieldPlace;
use egui::Ui;
use toml::Value;

use super::{FieldSpot, FormAnswer};

/// What says whether something is in a list, or in one of the lists it has.
#[derive(Debug, Clone, Copy)]
pub struct HeldView<'a> {
    /// The list.
    pub spot: &'a FieldSpot<'a>,
    /// What is in it or not.
    pub held: &'a Value,
}

impl HeldView<'_> {
    /// Draws a box that is ticked when it is there.
    pub fn show(&self, ui: &mut Ui, changes: &mut FormAnswer) {
        let mut is_held = self.find().is_some();
        if ui.checkbox(&mut is_held, "").changed() {
            changes.push(self.change());
        }
    }

    /// What takes it away when it is there, and puts it there when it is not.
    fn change(&self) -> BenchChange {
        let key = self.spot.key.clone();
        if let Some(place) = self.find() {
            return BenchChange::Take { key, place };
        }
        let new = self.spot.field.and_then(|field| field.new.as_ref());
        let value = new.unwrap_or(self.held).clone();
        if self.spot.value().is_none() {
            return BenchChange::Set {
                key,
                place: self.spot.place.clone(),
                value: Value::Array(vec![value]),
            };
        }
        BenchChange::Insert {
            key,
            place: self.spot.place.item(self.spot.items().len()),
            value,
        }
    }

    /// Where it is, or where the list is that has nothing else.
    fn find(&self) -> Option<FieldPlace> {
        let place = &self.spot.place;
        self.spot.items().iter().enumerate().find_map(|(position, item)| {
            if item == self.held {
                return Some(place.item(position));
            }
            let inner = item.as_array()?;
            let found = inner.iter().position(|item| item == self.held)?;
            let list = place.item(position);
            Some(if inner.len() == 1 { list } else { list.item(found) })
        })
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::DefinitionKind;
    use capsule_content::definition::form::FormField;
    use capsule_content::layer::DefinitionKey;
    use toml::Table;

    use super::*;

    /// What a box does to a mission, once it is clicked.
    fn clicked(mission: &str) -> BenchChange {
        let field =
            "at = 'unlist'\nholds = { test = 'lost', count = 1 }\nnew = [{ test = 'lost', count = 1 }]";
        let field: FormField = toml::from_str(field).expect("a field");
        let table: Table = mission.parse().expect("a mission");
        let spot = FieldSpot {
            key: DefinitionKey {
                kind: DefinitionKind::Mission,
                id: "duel".parse().expect("a name"),
            },
            place: field.at.clone(),
            table: &table,
            field: Some(&field),
            known: None,
            depth: 0,
        };
        let held = field.holds.as_ref().expect("a condition");
        HeldView { spot: &spot, held }.change()
    }

    fn place(text: &str) -> Option<FieldPlace> {
        Some(text.parse().expect("a place"))
    }

    #[test]
    fn what_is_not_there_is_added_at_the_end() {
        let change = clicked("unlist = [[{ test = 'won' }]]");
        assert_eq!(change.place().cloned(), place("unlist[1]"));
        let BenchChange::Insert { value, .. } = change else {
            panic!("an item is added");
        };
        assert_eq!(value.to_string(), "[{ test = \"lost\", count = 1 }]");
        assert!(matches!(clicked(""), BenchChange::Set { .. }));
    }

    #[test]
    fn what_is_there_is_taken_away_with_the_list_that_only_has_it() {
        let alone = clicked("unlist = [[{ test = 'won' }], [{ test = 'lost', count = 1 }]]");
        assert_eq!(alone.place().cloned(), place("unlist[1]"));
        let among = clicked("unlist = [[{ test = 'won' }, { test = 'lost', count = 1 }]]");
        assert_eq!(among.place().cloned(), place("unlist[0][1]"));
        assert!(matches!(among, BenchChange::Take { .. }));
    }
}
