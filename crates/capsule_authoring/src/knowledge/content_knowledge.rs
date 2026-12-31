use std::collections::{BTreeMap, BTreeSet};

use capsule_content::definition::DefinitionKind;
use capsule_content::layer::LayerStack;
use toml::Table;

use super::FieldKnowledge;
use capsule_content::place::{FieldPlace, FieldStep};

/// Kinds whose names say nothing when a text is one of them: anything can have the name of a table.
const UNTOLD_KINDS: [DefinitionKind; 4] = [
    DefinitionKind::Table,
    DefinitionKind::Text,
    DefinitionKind::Script,
    DefinitionKind::Rules,
];

/// What every kind of definition can have.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ContentKnowledge {
    kinds: BTreeMap<DefinitionKind, FieldKnowledge>,
}

impl ContentKnowledge {
    /// Learns from every definition that is there.
    #[must_use]
    pub fn learn(tables: &LayerStack) -> Self {
        let mut kinds = BTreeMap::<DefinitionKind, FieldKnowledge>::new();
        let mut names = BTreeMap::<DefinitionKind, BTreeSet<&str>>::new();
        for (key, definition) in tables.definitions() {
            names.entry(key.kind).or_default().insert(key.id.as_str());
            let known = kinds.entry(key.kind).or_default();
            known.learn_table(&definition.table);
        }
        let kind_of = |field: &str, texts: &BTreeSet<String>| {
            let mut kinds = names.iter().filter(|(kind, names)| {
                !UNTOLD_KINDS.contains(kind) && texts.iter().all(|text| names.contains(text.as_str()))
            });
            let first = kinds.next().map(|(kind, _)| *kind)?;
            // The name of the field chooses between the kinds that have the same names.
            let named = kinds.find(|(kind, _)| kind.folder().trim_end_matches('s') == field);
            Some(named.map_or(first, |(kind, _)| *kind))
        };
        for known in kinds.values_mut() {
            known.settle("", &kind_of);
        }
        Self { kinds }
    }

    /// What is known of the definitions of a kind.
    #[must_use]
    pub fn of(&self, kind: DefinitionKind) -> Option<&FieldKnowledge> {
        self.kinds.get(&kind)
    }

    /// What is known of a place of a definition.
    #[must_use]
    pub fn at(&self, kind: DefinitionKind, table: &Table, place: &FieldPlace) -> Option<&FieldKnowledge> {
        let mut known = self.of(kind)?;
        let mut here = FieldPlace::default();
        for step in &place.0 {
            let current = if here.0.is_empty() {
                Some(table)
            } else {
                here.read(table).and_then(toml::Value::as_table)
            };
            known = match step {
                FieldStep::Field(name) => known.field(current, name)?,
                FieldStep::Item(_) => known.items.as_deref()?,
            };
            here.0.push(step.clone());
        }
        Some(known)
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::layer::{DefinitionKey, Layer};

    use super::*;
    use crate::knowledge::ValueShape;

    fn table(text: &str) -> Table {
        toml::from_str(text).expect("a table")
    }

    fn learnt(definitions: &[(DefinitionKind, &str, &str)]) -> ContentKnowledge {
        let mut layer = Layer::new("test".to_owned());
        for (kind, id, text) in definitions {
            let id = id.parse().expect("a name");
            layer
                .definitions
                .insert(DefinitionKey { kind: *kind, id }, table(text));
        }
        let mut stack = LayerStack::default();
        stack.push(layer).expect("definitions");
        ContentKnowledge::learn(&stack)
    }

    fn at<'a>(known: &'a ContentKnowledge, own: &Table, place: &str) -> Option<&'a FieldKnowledge> {
        known.at(DefinitionKind::Mission, own, &place.parse().expect("a place"))
    }

    #[test]
    fn a_field_can_have_what_the_others_have() {
        let known = learnt(&[
            (
                DefinitionKind::Mission,
                "one",
                "stars = 1\nstage = 'st00'\nspeed = 1",
            ),
            (
                DefinitionKind::Mission,
                "two",
                "stars = 4\nstage = 'st01'\nspeed = 1.5",
            ),
            (DefinitionKind::Stage, "st00", ""),
            (DefinitionKind::Stage, "st01", ""),
        ]);
        let own = table("stars = 2");
        let stars = at(&known, &own, "stars").expect("a field");
        assert_eq!(stars.range, Some([1.0, 4.0]));
        assert!(stars.is_whole());
        assert!(!at(&known, &own, "speed").expect("a field").is_whole());
        let stage = at(&known, &own, "stage").expect("a field");
        assert_eq!(stage.names, Some(DefinitionKind::Stage));
        assert!(stage.shapes.contains(&ValueShape::Text));
        assert_eq!(at(&known, &own, "nothing"), None);
    }

    #[test]
    fn a_step_only_has_the_fields_of_its_sort() {
        let known = learnt(&[
            (
                DefinitionKind::Mission,
                "one",
                "before = [{ act = 'wait', ticks = 60 }, { act = 'hide', seat = 2 }]",
            ),
            (DefinitionKind::Screen, "wait", ""),
            (DefinitionKind::Screen, "hide", ""),
        ]);
        let own = table("before = [{ act = 'wait' }]");
        let step = at(&known, &own, "before[0]").expect("a step");
        let first = own["before"][0].as_table().expect("a table");
        assert_eq!(step.missing_fields(first), ["ticks"]);
        // Screens have the same names as the acts by chance.
        let act = at(&known, &own, "before[0].act").expect("a field");
        assert_eq!(act.names, None);
    }
}
