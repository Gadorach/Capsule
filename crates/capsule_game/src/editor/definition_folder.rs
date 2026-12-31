use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use capsule_authoring::writing::table_text;
use capsule_content::layer::typed_text;
use serde::Serialize;
use serde::de::DeserializeOwned;
use toml::Table;

use super::EditorError;
use super::listed_definition::ListedDefinition;
use crate::settings::{SettingsError, read_file, write_file};

/// A folder that has definitions, those of the game or those of a mod.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefinitionFolder(pub PathBuf);

/// What becomes of the entries of a definition, those without any value going away.
pub type EntryChanges<T> = BTreeMap<<T as ListedDefinition>::Key, Option<<T as ListedDefinition>::Entry>>;

impl DefinitionFolder {
    /// Changes the entries of a definition, `new` making the one that is missing.
    ///
    /// The definition goes away with its last entry.
    ///
    /// # Errors
    /// Fails when the file cannot be read or written.
    pub fn change<T: ListedDefinition + Serialize + DeserializeOwned>(
        &self,
        id: &str,
        new: impl FnOnce() -> T,
        changes: EntryChanges<T>,
    ) -> Result<(), EditorError> {
        let path = self.0.join(T::KIND.folder()).join(format!("{id}.toml"));
        let text = read_file(&path)?;
        let mut definition = match &text {
            None => new(),
            Some(text) => typed_text(text).map_err(|source| SettingsError::Invalid {
                path: path.clone(),
                source: Box::new(source),
            })?,
        };
        let entries = definition.entries();
        for (key, value) in changes {
            match value {
                Some(value) => entries.insert(key, value),
                None => entries.remove(&key),
            };
        }
        if !entries.is_empty() {
            let table = Table::try_from(&definition)?;
            write_file(&path, &table_text(text.as_deref().unwrap_or_default(), &table)?)?;
        } else if text.is_some() {
            fs::remove_file(&path).map_err(|source| SettingsError::Unwritable { path, source })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::audio::{SoundName, SoundtrackDefinition};

    use super::*;

    #[test]
    fn a_definition_goes_away_with_its_last_entry() {
        let root = std::env::temp_dir().join(format!("capsule_definition_folder_{}", std::process::id()));
        let folder = DefinitionFolder(root.clone());
        let change = |changes: &[(&str, Option<i64>)]| {
            let changes = changes
                .iter()
                .map(|(name, music)| ((*name).to_owned(), music.map(SoundName::Number)));
            let new = || SoundtrackDefinition {
                screen: "garage".parse().expect("a name"),
                musics: BTreeMap::new(),
            };
            folder
                .change("garage", new, changes.collect())
                .expect("a folder that can be changed");
            fs::read_to_string(root.join("soundtracks").join("garage.toml")).ok()
        };
        assert_eq!(change(&[("6", None)]), None);
        let text = change(&[("6", Some(24)), ("7", Some(1))]).expect("a file");
        assert_eq!(text, "screen = \"garage\"\n\n[musics]\n6 = 24\n7 = 1\n");
        let text = change(&[("6", None)]).expect("a file");
        assert_eq!(text, "screen = \"garage\"\n\n[musics]\n7 = 1\n");
        assert_eq!(change(&[("7", None)]), None);
        fs::remove_dir_all(&root).expect("a folder that can be removed");
    }
}
