use std::collections::BTreeMap;

use capsule_content::definition::TextDefinition;
use capsule_content::definition::common::{DefinitionId, LocalisedText};

/// Language used when a text does not exist in those of the player.
const FALLBACK_LANGUAGE: &str = "en";
/// What the name of a player replaces in a text.
const NAME_MARK: &str = "{name}";
const INTERFACE_TEXTS: &str = "interface";
const COLOUR_TEXTS: &str = "colours";
const CONTROL_TEXTS: &str = "controls";
const MOVEMENT_TEXTS: &str = "movements";
const FIELD_TEXTS: &str = "fields";
const CHOICE_TEXTS: &str = "choices";
const DISC_TEXTS: &str = "discs";

/// The texts the player reads, in the languages of the player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterfaceTexts {
    languages: Vec<String>,
    definitions: BTreeMap<DefinitionId, TextDefinition>,
}

impl InterfaceTexts {
    /// Uses the languages of the player, the favourite one first.
    pub fn new(definitions: BTreeMap<DefinitionId, TextDefinition>, mut languages: Vec<String>) -> Self {
        languages.push(FALLBACK_LANGUAGE.to_owned());
        Self {
            languages,
            definitions,
        }
    }

    /// A text of the menus or of the battle.
    pub fn interface<'a>(&'a self, name: &'a str) -> &'a str {
        self.named(INTERFACE_TEXTS, name)
    }

    /// A text of the menus that is about a player.
    pub fn about(&self, name: &str, player: &str) -> String {
        self.interface(name).replace(NAME_MARK, player)
    }

    /// Name of a colour.
    pub fn colour<'a>(&'a self, name: &'a str) -> &'a str {
        self.named(COLOUR_TEXTS, name)
    }

    /// Name of a control, or of a button of the mouse.
    pub fn control<'a>(&'a self, name: &'a str) -> &'a str {
        self.named(CONTROL_TEXTS, name)
    }

    /// What a field of the definitions is, if it has a known use.
    pub fn field(&self, name: &str) -> Option<&str> {
        self.find(FIELD_TEXTS, name)
    }

    /// What a value that a field can have is, if it has a known use.
    pub fn choice(&self, name: &str) -> Option<&str> {
        self.find(CHOICE_TEXTS, name)
    }

    /// Name of the edition of the game whose disc has this identifier, if it is known.
    pub fn disc(&self, game_id: &str) -> Option<&str> {
        self.find(DISC_TEXTS, game_id)
    }

    /// The languages of the player, the favourite one first.
    pub fn languages(&self) -> &[String] {
        &self.languages
    }

    /// What a movement of a borg is, by its name in the definitions, if it has a known use.
    ///
    /// Those of a kind have a number, which is written after what they are.
    pub fn movement(&self, name: &str) -> Option<String> {
        let title = |name| self.find(MOVEMENT_TEXTS, name);
        if let Some(title) = title(name) {
            return Some(title.to_owned());
        }
        let (kind, number) = name.rsplit_once('_')?;
        let number: u32 = number.parse().ok()?;
        Some(format!("{} {number}", title(kind)?))
    }

    /// Name of a definition, or its identifier when it has none.
    pub fn definition<'a>(&self, name: &'a LocalisedText, id: &'a DefinitionId) -> &'a str {
        self.choose(name).unwrap_or(id.as_str())
    }

    fn named<'a>(&'a self, definition: &str, name: &'a str) -> &'a str {
        self.find(definition, name).unwrap_or(name)
    }

    fn find(&self, definition: &str, name: &str) -> Option<&str> {
        let texts = self.definitions.iter();
        texts
            .filter(|(id, _)| id.as_str() == definition)
            .find_map(|(_, texts)| self.choose(texts.0.get(name)?))
    }

    /// A text in the languages of the player.
    pub fn choose<'a>(&self, text: &'a LocalisedText) -> Option<&'a str> {
        text.in_languages(self.languages.iter().map(String::as_str))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_movement_is_called_by_its_own_name_or_by_its_kind() {
        let movements = toml::from_str(
            r#"
            walk = { en = "Walk", fr = "Marche" }
            shot = { en = "Shot", fr = "Tir" }
            shot_2 = { en = "Charge" }
            "#,
        );
        let id = DefinitionId::try_from(MOVEMENT_TEXTS.to_owned()).expect("an identifier");
        let texts = BTreeMap::from([(id, movements.expect("texts"))]);
        let texts = InterfaceTexts::new(texts, vec!["fr".to_owned()]);
        let called = |name| texts.movement(name);
        assert_eq!(called("walk").as_deref(), Some("Marche"));
        assert_eq!(called("shot_12").as_deref(), Some("Tir 12"));
        assert_eq!(called("shot_2").as_deref(), Some("Charge"));
        assert_eq!(called("shot_far"), None);
        assert_eq!(called("hop"), None);
    }
}
