use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use capsule_content::layer::{DefinitionKey, Layer, SCRIPT_FIELD};
use toml::{Table, Value};
use toml_edit::DocumentMut;

use super::document_update::update;
use super::{FileChange, WritingError};

/// The files of the definitions of a mod.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefinitionFiles {
    /// Their folder.
    pub folder: PathBuf,
}

impl DefinitionFiles {
    /// What becomes of the files so that they have a layer in the place of the one they had.
    ///
    /// # Errors
    /// Fails when a file that changes cannot be read.
    pub fn changes(&self, saved: &Layer, wanted: &Layer) -> Result<Vec<FileChange>, WritingError> {
        let mut changes = Vec::new();
        let gone = saved.definitions.keys();
        let gone = gone.filter(|key| !wanted.definitions.contains_key(*key));
        for key in wanted.definitions.keys().chain(gone) {
            let (before, after) = (saved.definitions.get(key), wanted.definitions.get(key));
            if before != after {
                self.change(key, before, after, &mut changes)?;
            }
        }
        Ok(changes)
    }

    fn change(
        &self,
        key: &DefinitionKey,
        before: Option<&Table>,
        after: Option<&Table>,
        changes: &mut Vec<FileChange>,
    ) -> Result<(), WritingError> {
        let before = before.cloned().unwrap_or_default();
        let mut after = after.cloned();
        let path = key.file(&self.folder);
        let text = read(&path)?;
        let mut document = text.as_deref().unwrap_or_default().parse::<DocumentMut>();
        let document = document.as_mut().map_err(|source| WritingError::Syntax {
            path: path.clone(),
            source: source.clone(),
        })?;
        if !document.contains_key(SCRIPT_FIELD) {
            let script = after.as_mut().and_then(|after| after.remove(SCRIPT_FIELD));
            let script = script.as_ref().and_then(Value::as_str).map(str::to_owned);
            if before.get(SCRIPT_FIELD).and_then(Value::as_str) != script.as_deref() {
                changes.push(FileChange {
                    path: key.script(&self.folder),
                    text: script,
                });
            }
        }
        // A script can be all there is of a definition.
        let is_told = |after: &Table| text.is_some() || !after.is_empty() || !self.has_script(key, changes);
        let new = after.filter(is_told).map(|after| {
            let before = if text.is_some() { before } else { Table::new() };
            update(document.as_table_mut(), &before, &after);
            document.to_string()
        });
        if new != text {
            changes.push(FileChange { path, text: new });
        }
        Ok(())
    }

    /// Whether a definition has a script once its files have changed.
    fn has_script(&self, key: &DefinitionKey, changes: &[FileChange]) -> bool {
        let path = key.script(&self.folder);
        let change = changes.iter().find(|change| change.path == path);
        change.map_or_else(|| path.is_file(), |change| change.text.is_some())
    }
}

fn read(path: &Path) -> Result<Option<String>, WritingError> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(source) if source.kind() == ErrorKind::NotFound => Ok(None),
        Err(source) => Err(WritingError::Unreadable {
            path: path.to_owned(),
            source,
        }),
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::DefinitionKind;

    use super::*;

    struct Folder(DefinitionFiles);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("capsule_{name}_{}", std::process::id()));
            Self(DefinitionFiles { folder })
        }

        fn write(&self, changes: Vec<FileChange>) {
            for change in changes {
                let folder = change.path.parent().expect("a folder");
                fs::create_dir_all(folder).expect("a folder");
                match change.text {
                    Some(text) => fs::write(&change.path, text).expect("a file"),
                    None => fs::remove_file(&change.path).expect("a file"),
                }
            }
        }

        fn read(&self) -> Layer {
            Layer::read("test".to_owned(), &self.0.folder).expect("definitions")
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0.folder).expect("a folder");
        }
    }

    fn layer(definitions: &[(DefinitionKind, &str, &str)]) -> Layer {
        let mut layer = Layer::new("test".to_owned());
        for (kind, id, text) in definitions {
            let id = id.parse().expect("a name");
            let table = toml::from_str(text).expect("a table");
            layer.definitions.insert(DefinitionKey { kind: *kind, id }, table);
        }
        layer
    }

    #[test]
    fn what_is_written_is_what_is_read() {
        let folder = Folder::new("definition_files");
        let empty = Layer::new("test".to_owned());
        let first = layer(&[
            (DefinitionKind::Borg, "blue", "based_on = 'red'\nhealth = 150"),
            (
                DefinitionKind::Screen,
                "title",
                "script = 'fn update(screen) {}'\nwait = 3",
            ),
            (DefinitionKind::Script, "shared", "script = 'fn help() {}'"),
            (DefinitionKind::Group, "nothing", ""),
        ]);
        folder.write(folder.0.changes(&empty, &first).expect("changes"));
        assert_eq!(folder.read(), first);
        assert!(!folder.0.folder.join("scripts").join("shared.toml").exists());
        let second = layer(&[
            (DefinitionKind::Borg, "blue", "based_on = 'red'\nhealth = 170"),
            (DefinitionKind::Screen, "title", "wait = 4"),
        ]);
        let changes = folder.0.changes(&first, &second).expect("changes");
        assert_eq!(changes.len(), 5);
        folder.write(changes);
        assert_eq!(folder.read(), second);
        assert_eq!(folder.0.changes(&second, &second).expect("changes"), []);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_left_alone() {
        let folder = Folder::new("definition_files_wrong");
        let wrong = FileChange {
            path: folder.0.folder.join("borgs").join("blue.toml"),
            text: Some("health = ".to_owned()),
        };
        folder.write(vec![wrong]);
        let wanted = layer(&[(DefinitionKind::Borg, "blue", "health = 1")]);
        let changes = folder.0.changes(&Layer::new("test".to_owned()), &wanted);
        assert!(matches!(changes, Err(WritingError::Syntax { .. })));
    }
}
