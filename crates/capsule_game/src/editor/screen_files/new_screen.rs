use std::collections::BTreeSet;

use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::contents::AddedLayer;
use capsule_content::layer::BASE_FIELD;
use capsule_content::library::ContentLibrary;
use toml::Table;

use super::ScreenFile;
use crate::editor::{EditedMod, EditorError, identifier};

/// The screen that every empty one is a copy of, which is nothing by itself.
pub const EMPTY_SCREEN: &str = "blank";

/// Field of what the player calls a screen.
const NAME_FIELD: &str = "name";
/// Identifier of a screen whose name has no letter that an identifier can have.
const UNNAMED: &str = "screen";

/// A screen the player makes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewScreen {
    /// What the player calls it.
    pub name: String,
    /// The screen it is a copy of.
    pub base: DefinitionId,
    /// Name of a flat layer it has besides those of the other screen, if any.
    pub layer: Option<String>,
}

impl NewScreen {
    /// Adds the screen to a mod, and gives its identifier, which no other screen has.
    ///
    /// # Errors
    /// Fails when the mod cannot be written.
    pub fn add(
        &self,
        library: &ContentLibrary,
        modification: &EditedMod,
    ) -> Result<DefinitionId, EditorError> {
        let folder = modification.open()?;
        let name = self.name.trim();
        let stem = identifier(name);
        let has_letters = stem.contains(|letter: char| letter.is_ascii_alphanumeric());
        let stem = if has_letters { stem } else { UNNAMED.to_owned() };
        let mut id: DefinitionId = stem.parse()?;
        let mut number = 1;
        let mut file = ScreenFile::read(&folder, &id)?;
        while library.screens.contains_key(&id) || file.is_there() {
            number += 1;
            id = format!("{stem}_{number}").parse()?;
            file = ScreenFile::read(&folder, &id)?;
        }
        file.set(BASE_FIELD, self.base.as_str());
        if !name.is_empty() {
            file.set(NAME_FIELD, self.names(library, name));
        }
        if let Some(layer) = &self.layer {
            let base = library.screens.get(&self.base);
            let before = base.map(|base| base.contents.clone()).unwrap_or_default();
            let mut after = before.clone();
            after.layers.insert(layer.clone(), AddedLayer::default());
            file.change_contents(&before, &after)?;
        }
        file.write()?;
        Ok(id)
    }

    /// The name in every language, so that nobody reads the one of the screen it is a copy of.
    fn names(&self, library: &ContentLibrary, name: &str) -> Table {
        let base = library.screens.get(&self.base);
        let known = base.into_iter().flat_map(|base| base.name.0.keys());
        let languages: BTreeSet<_> = known.chain(&library.languages).collect();
        let names = languages.into_iter();
        names.map(|language| (language.clone(), name.into())).collect()
    }
}
