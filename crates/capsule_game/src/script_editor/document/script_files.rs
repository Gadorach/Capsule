use std::collections::BTreeMap;
use std::fs;
use std::iter;
use std::path::{Path, PathBuf};

use capsule_content::definition::DefinitionKind;
use capsule_content::definition::common::DefinitionId;
use capsule_content::layer::{BASE_FIELD, DefinitionKey, Layer, LayerError, LayerStack};
use capsule_content::library::ContentLibrary;
use capsule_content::modification::Modification;
use toml::{Table, Value};
use toml_edit::{Array, DocumentMut, InlineTable, Item};

use super::{ScriptEditorError, ScriptOwner, ScriptSource};
use crate::editor::{EditedMod, EditorFolders};
use crate::settings::{read_file, write_file};

const SCRIPT_EXTENSION: &str = "rhai";
const DEFINITION_EXTENSION: &str = "toml";
/// Field of a definition that has the script written next to it.
const SCRIPT: &str = "script";
/// Field of a screen that names the shared scripts it uses.
const USES: &str = "uses";
/// Field of what completes a list instead of replacing it.
const ADD: &str = "add";
/// Name of the definitions of the game among the layers.
const GAME: &str = "game";

/// Where the scripts are read, and where those the player changes are written.
#[derive(Debug, Clone, Copy)]
pub struct ScriptFiles<'a> {
    /// The definitions of the game.
    pub folders: &'a EditorFolders,
    /// What the game has read.
    pub library: &'a ContentLibrary,
    /// The mod that receives the changes.
    pub receiver: &'a EditedMod,
}

impl ScriptFiles<'_> {
    /// Reads a script as the files are now.
    ///
    /// # Errors
    /// Fails when a file cannot be read or is not valid.
    pub fn read(&self, key: &DefinitionKey) -> Result<ScriptSource, ScriptEditorError> {
        let own = Layer::read_definition(GAME.to_owned(), self.definitions(), key)?;
        let own = own.definitions.get(key);
        let mut source = self.original(key)?;
        source.written = own.and_then(script_of);
        match own.and_then(|table| table.get(USES)) {
            Some(Value::Table(uses)) => source.added = uses.get(ADD).map(names).unwrap_or_default(),
            // Nothing stays of the list that the mod replaces.
            Some(uses) => (source.uses, source.added) = (Vec::new(), names(uses)),
            None => {}
        }
        Ok(source)
    }

    /// The script without the mod that receives the changes.
    fn original(&self, key: &DefinitionKey) -> Result<ScriptSource, ScriptEditorError> {
        let needed = self.needed(key)?;
        let mut layers = LayerStack::default();
        layers.push(read_definitions(GAME, &self.folders.game.0, &needed)?)?;
        let mut owner = None;
        for modification in &self.library.modifications.loaded {
            if modification.manifest.id == *self.receiver.id() {
                continue;
            }
            let folder = modification.folder.join(Modification::DEFINITIONS_FOLDER);
            let layer = read_definitions(modification.manifest.id.as_str(), &folder, &needed)?;
            if layer.definitions.get(key).and_then(script_of).is_some() {
                owner = Some(self.name_of(modification));
            }
            layers.push(layer)?;
        }
        let definition = layers.definitions().get(key).map(|definition| &definition.table);
        Ok(ScriptSource {
            original: definition.and_then(script_of),
            owner,
            uses: definition
                .and_then(|table| table.get(USES))
                .map(names)
                .unwrap_or_default(),
            ..ScriptSource::default()
        })
    }

    /// A definition, then all those it is a copy of.
    fn needed(&self, key: &DefinitionKey) -> Result<Vec<DefinitionKey>, LayerError> {
        let mods = self.library.modifications.loaded.iter();
        let folders = mods.map(|modification| modification.folder.join(Modification::DEFINITIONS_FOLDER));
        let folders: Vec<_> = iter::once(self.folders.game.0.clone()).chain(folders).collect();
        let mut needed = vec![key.clone()];
        let mut place = 0;
        while let Some(key) = needed.get(place).cloned() {
            for folder in &folders {
                let layer = Layer::read_definition(GAME.to_owned(), folder, &key)?;
                let bases = layer
                    .definitions
                    .get(&key)
                    .and_then(|table| table.get(BASE_FIELD));
                for id in bases.map(base_names).unwrap_or_default() {
                    let base = DefinitionKey { kind: key.kind, id };
                    if !needed.contains(&base) {
                        needed.push(base);
                    }
                }
            }
            place += 1;
        }
        Ok(needed)
    }

    /// The displayed name of a mod.
    fn name_of(&self, modification: &Modification) -> String {
        let languages = self.library.languages.iter().map(String::as_str);
        modification.manifest.name.in_languages(languages).to_owned()
    }

    /// The mods that give the text of the scripts of a kind, whether the game has read it or not.
    ///
    /// The mod that receives the changes comes before the others.
    pub fn owners(&self, kind: DefinitionKind) -> BTreeMap<DefinitionId, ScriptOwner> {
        let mut owners = BTreeMap::new();
        let others = self.library.modifications.loaded.iter();
        for modification in others.filter(|known| known.manifest.id != *self.receiver.id()) {
            let folder = modification.folder.join(Modification::DEFINITIONS_FOLDER);
            let owner = ScriptOwner::Other(self.name_of(modification));
            owners.extend(scripts_in(&folder, kind).map(|id| (id, owner.clone())));
        }
        owners.extend(scripts_in(&self.definitions(), kind).map(|id| (id, ScriptOwner::Receiver)));
        owners
    }

    /// Writes a script into the mod, which loses the one that is not different from the original.
    ///
    /// # Errors
    /// Fails when a file cannot be written or removed.
    pub fn write(
        &self,
        key: &DefinitionKey,
        source: &ScriptSource,
        text: &str,
        added: &[DefinitionId],
    ) -> Result<(), ScriptEditorError> {
        self.receiver.make()?;
        let path = self.path(key, SCRIPT_EXTENSION);
        if source.original.as_deref() == Some(text) {
            remove(path)?;
        } else {
            write_file(&path, text)?;
        }
        if source.added != added {
            self.write_uses(key, added)?;
        }
        Ok(())
    }

    /// Removes a script from the mod.
    ///
    /// # Errors
    /// Fails when a file cannot be removed.
    pub fn remove(&self, key: &DefinitionKey) -> Result<(), ScriptEditorError> {
        remove(self.path(key, SCRIPT_EXTENSION))
    }

    /// Writes the shared scripts that a screen uses besides those it has, what else the mod says of it staying there.
    fn write_uses(&self, key: &DefinitionKey, added: &[DefinitionId]) -> Result<(), ScriptEditorError> {
        let path = self.path(key, DEFINITION_EXTENSION);
        let text = read_file(&path)?.unwrap_or_default();
        let mut definition = match text.parse::<DocumentMut>() {
            Ok(definition) => definition,
            Err(source) => {
                let source = Box::new(source);
                return Err(ScriptEditorError::Definition { path, source });
            }
        };
        let list: Array = added.iter().map(DefinitionId::as_str).collect();
        let is_whole = definition.get(USES).is_some_and(Item::is_array);
        if added.is_empty() {
            definition.remove(USES);
        } else if is_whole {
            definition[USES] = list.into();
        } else {
            definition[USES] = InlineTable::from_iter([(ADD, list)]).into();
        }
        if definition.is_empty() {
            return remove(path);
        }
        Ok(write_file(&path, definition.to_string())?)
    }

    fn definitions(&self) -> PathBuf {
        self.receiver.definitions().0
    }

    fn path(&self, key: &DefinitionKey, extension: &str) -> PathBuf {
        let folder = self.definitions().join(key.kind.folder());
        folder.join(format!("{}.{extension}", key.id))
    }
}

/// The scripts of a kind among some definitions.
fn scripts_in(definitions: &Path, kind: DefinitionKind) -> impl Iterator<Item = DefinitionId> {
    let files = fs::read_dir(definitions.join(kind.folder()));
    let paths = files.into_iter().flatten().flatten().map(|file| file.path());
    let scripts = paths.filter(|path| {
        path.extension()
            .is_some_and(|extension| extension == SCRIPT_EXTENSION)
    });
    scripts.filter_map(|path| path.file_stem()?.to_str()?.parse().ok())
}

/// The script of a definition, whose lines end the same way on every machine.
fn script_of(table: &Table) -> Option<String> {
    Some(table.get(SCRIPT)?.as_str()?.replace("\r\n", "\n"))
}

/// What a folder says of some definitions.
fn read_definitions(name: &str, folder: &Path, keys: &[DefinitionKey]) -> Result<Layer, LayerError> {
    let mut layer = Layer::new(name.to_owned());
    for key in keys {
        let read = Layer::read_definition(name.to_owned(), folder, key)?;
        layer.definitions.extend(read.definitions);
    }
    Ok(layer)
}

/// The names of the definitions that one is a copy of, which are a list or a single one.
fn base_names(bases: &Value) -> Vec<DefinitionId> {
    match bases {
        Value::String(name) => name.parse().into_iter().collect(),
        bases => names(bases),
    }
}

/// The names of a list, those that are not valid being left out.
fn names(list: &Value) -> Vec<DefinitionId> {
    let names = list.as_array().into_iter().flatten();
    names.filter_map(|name| name.as_str()?.parse().ok()).collect()
}

/// Removes a file, which can already be missing.
fn remove(path: PathBuf) -> Result<(), ScriptEditorError> {
    if !path.is_file() {
        return Ok(());
    }
    fs::remove_file(&path).map_err(|source| ScriptEditorError::Remove { path, source })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::DefinitionFolder;
    use crate::tested_discs::{discs, library};

    #[test]
    fn a_script_of_a_copied_screen_is_read() {
        for disc in discs() {
            let library = library(&disc).expect("the disc is supported");
            let folders = EditorFolders {
                game: DefinitionFolder(library.paths.definitions()),
                mods: std::env::temp_dir().join("capsule tests").join("no mods"),
            };
            let receiver = EditedMod::named("Mine", &folders.mods, &library.modifications).expect("a mod");
            let files = ScriptFiles {
                folders: &folders,
                library: &library,
                receiver: &receiver,
            };
            let key = |id: &str| DefinitionKey {
                kind: DefinitionKind::Screen,
                id: id.parse().expect("a valid name"),
            };
            let copied = files.read(&key("versus_battle")).expect("a screen of the game");
            let copy = files.read(&key("online_battle")).expect("a copy of it");
            assert!(copied.original.is_some());
            assert!(copied.uses.iter().all(|used| copy.uses.contains(used)));
        }
    }
}
