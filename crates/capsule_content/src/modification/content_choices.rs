use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use crate::definition::DefinitionKind;
use crate::definition::common::DefinitionId;
use crate::layer::{DefinitionKey, Layer, LayerStack};

/// Name of the layer the choices make.
const LAYER: &str = "player";
/// Field of an addition that tells whether it is on.
const STATE_FIELD: &str = "is_on";

/// What the player has turned on or off, by name.
///
/// What is absent keeps its usual state.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ContentChoices {
    /// The mods.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub modifications: BTreeMap<DefinitionId, bool>,
    /// The additions of the game and of the mods.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub additions: BTreeMap<DefinitionId, bool>,
}

impl ContentChoices {
    /// The layer that turns the additions on and off, those that no layer has any more being left out.
    #[must_use]
    pub(crate) fn layer(&self, tables: &LayerStack) -> Layer {
        let mut layer = Layer::new(LAYER.to_owned());
        for (id, is_on) in &self.additions {
            let key = DefinitionKey {
                kind: DefinitionKind::Addition,
                id: id.clone(),
            };
            if tables.definitions().contains_key(&key) {
                let state = Table::from_iter([(STATE_FIELD.to_owned(), Value::Boolean(*is_on))]);
                layer.definitions.insert(key, state);
            }
        }
        layer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_changes_only_what_is_there() {
        let key = |id: &str| DefinitionKey {
            kind: DefinitionKind::Addition,
            id: id.parse().expect("a valid name"),
        };
        let mut layer = Layer::new("game".to_owned());
        let addition = toml::from_str("name = { en = 'Jump' }\nis_on = true").expect("a valid table");
        layer.definitions.insert(key("jump"), addition);
        let mut tables = LayerStack::default();
        tables.push(layer).expect("a valid layer");
        let choices = ContentChoices {
            additions: ["jump", "gone"].map(|id| (key(id).id, false)).into(),
            ..ContentChoices::default()
        };
        tables.push(choices.layer(&tables)).expect("a valid layer");
        let definitions = tables.definitions();
        assert_eq!(
            definitions[&key("jump")].table[STATE_FIELD].as_bool(),
            Some(false)
        );
        assert!(definitions[&key("jump")].table.contains_key("name"));
        assert!(!definitions.contains_key(&key("gone")));
    }

    #[test]
    fn choices_are_the_same_once_read_back() {
        let written = "[modifications]\nmoon = false\n\n[additions]\njump = true\n";
        let choices: ContentChoices = toml::from_str(written).expect("valid choices");
        assert_eq!(toml::to_string(&choices).as_deref(), Ok(written));
        assert_eq!(toml::to_string(&ContentChoices::default()).as_deref(), Ok(""));
    }
}
