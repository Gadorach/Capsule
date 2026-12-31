use std::collections::{BTreeMap, BTreeSet};

use toml::{Table, Value};

use super::merge::{is_removal, merge};
use super::{DefinitionKey, Layer, LayerError, MergedDefinition};
use crate::place::FieldPlace;

/// Field that names the definitions that one is a copy of.
pub const BASE_FIELD: &str = "based_on";

/// Layers put on top of each other.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LayerStack {
    definitions: BTreeMap<DefinitionKey, MergedDefinition>,
    /// Definitions that only mods that are off have.
    idle: BTreeSet<DefinitionKey>,
    /// What mods that are off say of definitions that others have too.
    idle_parts: Vec<Layer>,
}

impl LayerStack {
    /// An empty stack, whose layers can also complete or copy definitions that only mods that are off have.
    #[must_use]
    pub const fn beside(idle: BTreeSet<DefinitionKey>) -> Self {
        Self {
            definitions: BTreeMap::new(),
            idle,
            idle_parts: Vec::new(),
        }
    }

    /// The same stack, whose layers can also complete what mods that are off add to definitions that others have too.
    #[must_use]
    pub fn with_idle_parts(self, idle_parts: Vec<Layer>) -> Self {
        Self { idle_parts, ..self }
    }

    /// The merged definitions.
    #[must_use]
    pub const fn definitions(&self) -> &BTreeMap<DefinitionKey, MergedDefinition> {
        &self.definitions
    }

    /// Takes away a definition that lacks what only a mod that is off has.
    pub fn leave_out(&mut self, key: DefinitionKey) {
        self.definitions.remove(&key);
        self.idle.insert(key);
    }

    /// Takes away the part of a definition that lacks what only a mod that is off has, and tells whether it is one.
    pub fn leave_part_out(&mut self, key: &DefinitionKey, place: &FieldPlace) -> bool {
        let mut idle = self
            .idle_parts
            .iter()
            .filter_map(|layer| layer.definitions.get(key));
        let is_idle = idle.any(|table| place.read(table).is_some());
        let definition = self.definitions.get_mut(key).filter(|_| is_idle);
        definition.is_some_and(|definition| place.take(&mut definition.table).is_some())
    }

    /// Puts a layer on top.
    ///
    /// A definition with a `based_on` field starts as a copy of the definition it names, whatever the
    /// order of both in the layer.
    /// The field can also give a list of definitions, each one completing the ones before it.
    ///
    /// # Errors
    /// Fails when a definition is based on one that does not exist.
    pub fn push(&mut self, layer: Layer) -> Result<(), LayerError> {
        let mut waiting = Vec::new();
        for (key, mut table) in layer.definitions {
            if is_removal(&table) {
                self.definitions.remove(&key);
                continue;
            }
            match table.remove(BASE_FIELD) {
                None => self.complete(key, table, &layer.name),
                Some(base) => {
                    let Some(bases) = base_names(base) else {
                        return Err(LayerError::InvalidBase {
                            key,
                            layer: layer.name,
                        });
                    };
                    waiting.push(BasedDefinition { key, bases, table });
                }
            }
        }
        self.push_based(waiting, &layer.name)
    }

    /// What a definition becomes once a layer is put on top, without putting it there.
    ///
    /// # Errors
    /// Fails when it is based on a definition that does not exist.
    pub fn preview(
        &self,
        layer: &Layer,
        key: &DefinitionKey,
    ) -> Result<Option<MergedDefinition>, LayerError> {
        let mut trial = Self::beside(self.idle.clone()).with_idle_parts(self.idle_parts.clone());
        let mut needed = Layer::new(layer.name.clone());
        let mut waiting = vec![key.clone()];
        while let Some(key) = waiting.pop() {
            if let Some(definition) = self.definitions.get(&key) {
                trial.definitions.insert(key.clone(), definition.clone());
            }
            let Some(table) = layer.definitions.get(&key) else {
                continue;
            };
            let bases = table.get(BASE_FIELD).cloned().and_then(base_names);
            let bases = bases.into_iter().flatten().filter_map(|base| base.parse().ok());
            let bases = bases.map(|id| DefinitionKey { kind: key.kind, id });
            waiting.extend(bases.filter(|base| *base != key && !needed.definitions.contains_key(base)));
            needed.definitions.insert(key, table.clone());
        }
        trial.push(needed)?;
        Ok(trial.definitions.remove(key))
    }

    fn push_based(&mut self, mut waiting: Vec<BasedDefinition>, layer: &str) -> Result<(), LayerError> {
        while !waiting.is_empty() {
            let ready = waiting
                .iter()
                .position(|definition| self.missing_base(definition, &waiting).is_none());
            let Some(ready) = ready else {
                let base = self
                    .missing_base(&waiting[0], &waiting)
                    .unwrap_or_default()
                    .to_owned();
                return Err(LayerError::MissingBase {
                    key: waiting.swap_remove(0).key,
                    layer: layer.to_owned(),
                    base,
                });
            };
            let definition = waiting.remove(ready);
            let start = self.start(&definition);
            self.definitions.insert(definition.key.clone(), start);
            self.complete(definition.key, definition.table, layer);
        }
        Ok(())
    }

    /// The first definition to copy that does not exist, or that waits for its own bases.
    fn missing_base<'a>(
        &self,
        definition: &'a BasedDefinition,
        waiting: &[BasedDefinition],
    ) -> Option<&'a str> {
        let is_missing = |base: &&String| {
            definition.base_key(base).is_none_or(|key| {
                let is_there = self.definitions.contains_key(&key) || self.idle.contains(&key);
                !is_there || waiting.iter().any(|other| other.key == key)
            })
        };
        definition.bases.iter().find(is_missing).map(String::as_str)
    }

    /// What a definition starts with, once all its bases exist.
    fn start(&self, definition: &BasedDefinition) -> MergedDefinition {
        let mut start = MergedDefinition::default();
        let keys = definition
            .bases
            .iter()
            .filter_map(|base| definition.base_key(base));
        for key in keys {
            let Some(base) = self.definitions.get(&key) else {
                start.is_partial = true;
                continue;
            };
            start.is_partial |= base.is_partial;
            merge(&mut start.table, base.table.clone());
            for layer in &base.layers {
                if !start.layers.contains(layer) {
                    start.layers.push(layer.clone());
                }
            }
        }
        start
    }

    fn complete(&mut self, key: DefinitionKey, table: Table, layer: &str) {
        let is_partial = self.idle.contains(&key);
        let start = || MergedDefinition {
            is_partial,
            ..MergedDefinition::default()
        };
        let definition = self.definitions.entry(key).or_insert_with(start);
        merge(&mut definition.table, table);
        definition.layers.push(layer.to_owned());
    }
}

struct BasedDefinition {
    key: DefinitionKey,
    bases: Vec<String>,
    table: Table,
}

impl BasedDefinition {
    /// The key of one of its bases, unless its name is not valid.
    fn base_key(&self, base: &str) -> Option<DefinitionKey> {
        Some(DefinitionKey {
            kind: self.key.kind,
            id: base.parse().ok()?,
        })
    }
}

/// The names that a base field gives, unless it contains something else.
fn base_names(base: Value) -> Option<Vec<String>> {
    match base {
        Value::String(name) => Some(vec![name]),
        Value::Array(names) => names
            .into_iter()
            .map(|name| match name {
                Value::String(name) => Some(name),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::definition::DefinitionKind;

    fn key(id: &str) -> DefinitionKey {
        DefinitionKey {
            kind: DefinitionKind::Borg,
            id: id.parse().expect("valid identifier"),
        }
    }

    fn layer(name: &str, definitions: &[(&str, &str)]) -> Layer {
        Layer {
            name: name.to_owned(),
            definitions: definitions
                .iter()
                .map(|(id, text)| (key(id), toml::from_str(text).expect("valid table")))
                .collect(),
        }
    }

    fn stack(layers: Vec<Layer>) -> Result<LayerStack, LayerError> {
        let mut stack = LayerStack::default();
        for layer in layers {
            stack.push(layer)?;
        }
        Ok(stack)
    }

    #[test]
    fn upper_layers_complete_lower_ones() {
        let stack = stack(vec![
            layer("disc", &[("ninja", "speed = 1\nheight = 2")]),
            layer("mod", &[("ninja", "speed = 9"), ("knight", "speed = 3")]),
        ])
        .expect("valid layers");
        let ninja = &stack.definitions()[&key("ninja")];
        assert_eq!(
            ninja.table,
            toml::from_str("speed = 9\nheight = 2").expect("valid table")
        );
        assert_eq!(ninja.layers, ["disc", "mod"]);
        assert!(stack.definitions().contains_key(&key("knight")));
    }

    #[test]
    fn a_definition_can_be_removed() {
        let stack = stack(vec![
            layer("disc", &[("ninja", "speed = 1")]),
            layer("mod", &[("ninja", "remove = true")]),
        ])
        .expect("valid layers");
        assert!(stack.definitions().is_empty());
    }

    #[test]
    fn a_copy_can_come_before_what_it_copies() {
        let stack = stack(vec![layer(
            "mod",
            &[
                ("a_grandchild", "based_on = 'child'\nheight = 5"),
                ("child", "based_on = 'parent'\nspeed = 2"),
                ("parent", "speed = 1\nheight = 1"),
            ],
        )])
        .expect("valid layers");
        assert_eq!(
            stack.definitions()[&key("a_grandchild")].table,
            toml::from_str("speed = 2\nheight = 5").expect("valid table")
        );
    }

    #[test]
    fn a_later_base_completes_the_ones_before() {
        let stack = stack(vec![layer(
            "mod",
            &[
                ("child", "based_on = ['walker', 'flyer']\nheight = 5"),
                ("walker", "speed = 1\nheight = 1\nsteps = 2"),
                ("flyer", "speed = 3\nwings = 2"),
            ],
        )])
        .expect("valid layers");
        assert_eq!(
            stack.definitions()[&key("child")].table,
            toml::from_str("speed = 3\nheight = 5\nsteps = 2\nwings = 2").expect("valid table")
        );
    }

    #[test]
    fn a_preview_is_what_the_layer_would_make() {
        let below = stack(vec![layer(
            "disc",
            &[
                ("ninja", "speed = 1\nheight = 2"),
                ("knight", "speed = 3"),
                ("tank", "speed = 0"),
            ],
        )])
        .expect("valid layers");
        let top = layer(
            "mod",
            &[
                ("ninja", "speed = 9"),
                ("samurai", "based_on = 'ninja'\nheight = 5"),
                ("ronin", "based_on = ['samurai', 'knight']"),
                ("tank", "remove = true"),
                ("lost", "based_on = 'nobody'"),
            ],
        );
        let mut merged = below.clone();
        let kept = ["ninja", "samurai", "ronin", "tank"];
        let mut valid = top.clone();
        valid.definitions.remove(&key("lost"));
        merged.push(valid).expect("a valid layer");
        for id in kept.into_iter().chain(["knight"]) {
            let preview = below.preview(&top, &key(id)).expect("a valid definition");
            assert_eq!(preview.as_ref(), merged.definitions().get(&key(id)), "{id}");
        }
        assert!(matches!(
            below.preview(&top, &key("lost")),
            Err(LayerError::MissingBase { .. })
        ));
    }

    #[test]
    fn what_completes_or_copies_a_definition_of_a_mod_that_is_off_is_partial() {
        let mut stack = LayerStack::beside(BTreeSet::from([key("ninja")]));
        let game = layer("disc", &[("tank", "speed = 0"), ("knight", "speed = 3")]);
        stack.push(game).expect("a valid layer");
        let top = layer(
            "mod",
            &[
                ("ninja", "speed = 9"),
                ("samurai", "based_on = 'ninja'\nheight = 5"),
                ("ronin", "based_on = ['knight', 'samurai']"),
                ("tank", "speed = 1"),
                ("tower", "based_on = 'tank'"),
            ],
        );
        let preview = stack.preview(&top, &key("samurai"));
        assert!(preview.expect("a valid definition").expect("a copy").is_partial);
        stack.push(top).expect("a valid layer");
        let partial = stack.definitions().iter().filter(|(_, one)| one.is_partial);
        let partial: Vec<_> = partial.map(|(key, _)| key.id.as_str()).collect();
        assert_eq!(partial, ["ninja", "ronin", "samurai"]);
    }

    #[test]
    fn what_is_left_out_can_still_be_completed_by_a_later_layer() {
        let mut stack = LayerStack::beside(BTreeSet::from([key("ninja")]));
        stack
            .push(layer("mod", &[("samurai", "based_on = 'ninja'\nheight = 5")]))
            .expect("a valid layer");
        stack.leave_out(key("samurai"));
        assert!(stack.definitions().is_empty());
        stack
            .push(layer("other", &[("ronin", "based_on = 'samurai'\nspeed = 1")]))
            .expect("a valid layer");
        assert!(stack.definitions()[&key("ronin")].is_partial);
    }

    #[test]
    fn only_the_parts_of_a_mod_that_is_off_are_left_out() {
        let off = layer("off", &[("ninja", "[jump]\nspeed = 1\nheight = 2")]);
        let mut stack = LayerStack::default().with_idle_parts(vec![off]);
        let names = [
            ("ninja", "[jump]\nspeed = 9\n[run]\nspeed = 3"),
            ("knight", "jump = 1"),
        ];
        stack.push(layer("mod", &names)).expect("a valid layer");
        let place = |text: &str| text.parse::<FieldPlace>().expect("a place");
        assert!(!stack.leave_part_out(&key("ninja"), &place("run")));
        assert!(!stack.leave_part_out(&key("knight"), &place("jump")));
        assert!(stack.leave_part_out(&key("ninja"), &place("jump")));
        assert!(!stack.leave_part_out(&key("ninja"), &place("jump")));
        let left = &stack.definitions()[&key("ninja")].table;
        assert_eq!(left.keys().collect::<Vec<_>>(), ["run"]);
    }

    #[test]
    fn copies_in_a_circle_are_an_error() {
        let result = stack(vec![layer(
            "mod",
            &[("first", "based_on = 'second'"), ("second", "based_on = 'first'")],
        )]);
        assert!(
            matches!(result, Err(LayerError::MissingBase { .. })),
            "{result:?}"
        );
    }
}
