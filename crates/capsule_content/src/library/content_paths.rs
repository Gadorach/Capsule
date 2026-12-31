use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::SharedContent;
use crate::definition::common::DefinitionId;
use crate::modification::{CarriedModification, CarriedReach, ContentChoices};

const DEFINITIONS_FOLDER: &str = "definitions";
const ASSETS_FOLDER: &str = "assets";
const REGIONS_FOLDER: &str = "regions";
const EDITIONS_FOLDER: &str = "editions";
/// What comes after the name of an edition for what it changes in the rules.
const EDITION_RULES: &str = "rules";
/// What stands for the name of an edition for what changes when players do not all have the same texts.
const SHARED_CONTENT: &str = "shared";
/// What lets several computers play together, with its modes.
const MULTIPLAYER_FOLDER: &str = "multiplayer";
const IMPORT_FILE: &str = "import.toml";
const IMPORTED_BORGS_FOLDER: &str = "import/borgs";

/// Where the content of the game is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentPaths {
    /// Files shipped with the game.
    pub content: PathBuf,
    /// Folders of the mods.
    pub modifications: Vec<PathBuf>,
    /// Disc image of the player.
    pub disc: PathBuf,
    /// Languages of the player, the favourite one first.
    pub languages: Vec<String>,
    /// What the player has turned on or off.
    pub choices: ContentChoices,
    /// What changes for a game whose players do not all have the same content, or nothing for any other one.
    pub shared: Option<SharedContent>,
    /// The mods that are only in memory, in the order they are loaded, after all the others.
    pub carried: Vec<Arc<CarriedModification>>,
}

impl ContentPaths {
    /// Definitions shipped with the game.
    #[must_use]
    pub fn definitions(&self) -> PathBuf {
        Self::definitions_of(&self.content)
    }

    /// Definitions among the files shipped with the game.
    #[must_use]
    pub fn definitions_of(content: &Path) -> PathBuf {
        content.join(DEFINITIONS_FOLDER)
    }

    /// Files that the disc does not have.
    #[must_use]
    pub fn assets(&self) -> PathBuf {
        Self::assets_of(&self.content)
    }

    /// The same files among those shipped with the game.
    #[must_use]
    pub fn assets_of(content: &Path) -> PathBuf {
        content.join(ASSETS_FOLDER)
    }

    /// Profiles of the supported discs.
    #[must_use]
    pub fn regions(&self) -> PathBuf {
        self.content.join(REGIONS_FOLDER)
    }

    /// What changes in the definitions with the edition of the game and with its language.
    #[must_use]
    pub fn editions(&self) -> PathBuf {
        self.content.join(EDITIONS_FOLDER)
    }

    /// What changes in the definitions with an edition of the game.
    #[must_use]
    pub fn edition(&self, game_id: &str) -> PathBuf {
        self.editions().join(game_id.to_lowercase())
    }

    /// What also changes in an edition of the game when it is read in one of its languages.
    #[must_use]
    pub fn edition_in(&self, game_id: &str, language: &str) -> PathBuf {
        let folder = format!("{}-{language}", game_id.to_lowercase());
        self.editions().join(folder)
    }

    /// What changes in a game whose players do not all have the same texts, whatever their editions are.
    #[must_use]
    pub fn shared_content(&self) -> PathBuf {
        self.edition(SHARED_CONTENT)
    }

    /// What an edition of the game changes in its rules, whatever its pictures and its texts are.
    #[must_use]
    pub fn edition_rules(&self, game_id: &str) -> PathBuf {
        self.edition_in(game_id, EDITION_RULES)
    }

    /// What lets several computers play together, which is laid out like a mod.
    #[must_use]
    pub fn multiplayer(&self) -> PathBuf {
        Self::multiplayer_of(&self.content)
    }

    /// The same part among the files shipped with the game.
    #[must_use]
    pub fn multiplayer_of(content: &Path) -> PathBuf {
        content.join(MULTIPLAYER_FOLDER)
    }

    /// How a disc becomes definitions.
    #[must_use]
    pub fn import(&self) -> PathBuf {
        self.content.join(IMPORT_FILE)
    }

    /// What the disc does not tell about each borg.
    #[must_use]
    pub fn imported_borgs(&self) -> PathBuf {
        self.content.join(IMPORTED_BORGS_FOLDER)
    }

    /// Whether a mod in memory that can change everything stands for the mod of this name.
    pub(super) fn is_replaced(&self, modification: &DefinitionId) -> bool {
        let mut carried = self.carried.iter();
        carried.any(|carried| carried.reach() == CarriedReach::Everything && carried.id() == modification)
    }

    /// The same content for the editors of the mods, without what only some players have.
    ///
    /// What everybody has stays, since a mod can complete it.
    #[must_use]
    pub fn for_editors(&self) -> Self {
        let mut paths = self.clone();
        paths
            .carried
            .retain(|carried| carried.reach() == CarriedReach::Everything);
        paths
    }

    /// Whether others only differ by the mods that are only in memory.
    #[must_use]
    pub fn is_same_but_carried(&self, other: &Self) -> bool {
        let without = |paths: &Self| Self {
            carried: Vec::new(),
            ..paths.clone()
        };
        without(self) == without(other)
    }

    /// Whether a folder has the files shipped with the game.
    #[must_use]
    pub fn is_content(folder: &Path) -> bool {
        folder.join(IMPORT_FILE).is_file()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edition_has_a_folder_and_others_for_each_language_and_for_its_rules() {
        let paths = ContentPaths {
            content: PathBuf::from("content"),
            modifications: Vec::new(),
            disc: PathBuf::new(),
            languages: Vec::new(),
            choices: ContentChoices::default(),
            shared: None,
            carried: Vec::new(),
        };
        assert_eq!(paths.edition("GG4P08"), Path::new("content/editions/gg4p08"));
        assert_eq!(
            paths.edition_in("GG4P08", "fr"),
            Path::new("content/editions/gg4p08-fr")
        );
        assert_eq!(
            paths.edition_rules("GG4P08"),
            Path::new("content/editions/gg4p08-rules")
        );
    }
}
