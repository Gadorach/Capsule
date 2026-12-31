use std::fs;
use std::path::Path;

use capsule_authoring::bench::{BenchChange, Workbench};
use capsule_authoring::knowledge::ContentKnowledge;
use capsule_authoring::writing::DefinitionFiles;
use capsule_content::layer::Layer;
use capsule_content::library::{ContentLayers, ContentPaths};

use super::OpeningError;
use crate::content_editor::ContentQuestion;
use crate::content_editor::neighbours::Neighbours;
use crate::editor::EditedMod;
use crate::settings::{SettingsError, write_file};

/// The definitions of a mod, on top of all the others.
#[derive(Debug)]
pub struct OpenedContent {
    /// The mod.
    pub modification: EditedMod,
    /// Its definitions while they are being changed.
    pub bench: Workbench,
    /// What the definitions can have.
    pub knowledge: ContentKnowledge,
}

impl OpenedContent {
    /// Reads the definitions of the game, the disc and the mods, those of a mod being on top.
    ///
    /// # Errors
    /// Fails when they cannot be read, or when those of the mod do not go with the others.
    pub fn read(paths: &ContentPaths, modification: EditedMod) -> Result<Self, OpeningError> {
        let id = modification.id().as_str();
        let definitions = modification.definitions().0;
        let own = if definitions.is_dir() {
            Layer::read(id.to_owned(), &definitions)?
        } else {
            Layer::new(id.to_owned())
        };
        let content = ContentLayers::read(&paths.for_editors())?;
        let mut below = content.stack();
        // A mod changes nothing of those that come after it.
        for layer in content.layers.into_iter().take_while(|layer| layer.name != id) {
            below.push(layer)?;
        }
        let mut all = below.clone();
        all.push(own.clone())?;
        Ok(Self {
            knowledge: ContentKnowledge::learn(&all),
            bench: Workbench::new(below, own)?,
            modification,
        })
    }

    /// Copies a file of the player into the mod, which is made if it does not exist, and names it where it was asked.
    ///
    /// # Errors
    /// Fails when the file cannot be copied.
    pub fn bring(&mut self, question: &ContentQuestion, path: &Path) -> Result<(), OpeningError> {
        let ContentQuestion { key, place, .. } = question;
        self.modification.make()?;
        let name = self.modification.add(path, key.kind.folder(), &question.stem())?;
        let mut changes = vec![BenchChange::Set {
            key: key.clone(),
            place: place.clone(),
            value: question.file.naming(name.as_str()),
        }];
        let neighbours = Neighbours {
            key,
            place,
            names: &question.without,
        };
        changes.extend(neighbours.take(&self.bench));
        self.bench.apply(&changes)?;
        self.bench.settle();
        Ok(())
    }

    /// Writes what has changed into the files of the mod, which is made if it does not exist.
    ///
    /// # Errors
    /// Fails when a file cannot be read or written.
    pub fn save(&mut self) -> Result<(), OpeningError> {
        let folder = self.modification.open()?.0;
        let files = DefinitionFiles { folder };
        for change in files.changes(self.bench.saved(), self.bench.draft())? {
            let path = change.path;
            match change.text {
                Some(text) => write_file(&path, &text)?,
                None => {
                    fs::remove_file(&path).map_err(|source| SettingsError::Unwritable { path, source })?
                }
            }
        }
        self.bench.mark_saved();
        Ok(())
    }
}
