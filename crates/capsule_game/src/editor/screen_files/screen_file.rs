use std::fs;
use std::path::PathBuf;

use capsule_authoring::writing::table_text;
use capsule_content::definition::DefinitionKind;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::contents::ScreenContents;
use capsule_content::layer::{BASE_FIELD, compose, difference};
use toml::{Table, Value};

use crate::editor::{DefinitionFolder, EditorError};
use crate::settings::{SettingsError, read_file, write_file};

/// Field of what a screen has besides its script.
const CONTENTS_FIELD: &str = "contents";
/// End of the names of the definitions.
const EXTENSION: &str = "toml";
/// End of the names of the scripts, which are beside them.
const SCRIPT_EXTENSION: &str = "rhai";

/// What a mod says of a screen.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenFile {
    path: PathBuf,
    /// What is written, if the file exists.
    text: Option<String>,
    table: Table,
}

impl ScreenFile {
    /// Reads what a folder of definitions says of a screen, which may be nothing.
    ///
    /// # Errors
    /// Fails when the file cannot be read or is not a definition.
    pub fn read(folder: &DefinitionFolder, screen: &DefinitionId) -> Result<Self, EditorError> {
        let folder = folder.0.join(DefinitionKind::Screen.folder());
        let path = folder.join(format!("{screen}.{EXTENSION}"));
        let text = read_file(&path)?;
        let table = toml::from_str(text.as_deref().unwrap_or_default());
        let table = table.map_err(|source| SettingsError::Invalid {
            path: path.clone(),
            source: Box::new(source),
        })?;
        Ok(Self { path, text, table })
    }

    /// Whether something is said of the screen.
    pub const fn is_there(&self) -> bool {
        self.text.is_some()
    }

    /// Whether the screen comes from this folder, instead of being one that others have and that it completes.
    pub fn is_whole(&self) -> bool {
        self.table.contains_key(BASE_FIELD) || self.path.with_extension(SCRIPT_EXTENSION).is_file()
    }

    /// Says something else of the screen.
    pub fn set(&mut self, field: &str, value: impl Into<Value>) {
        self.table.insert(field.to_owned(), value.into());
    }

    /// Says what makes other contents of those the screen has.
    ///
    /// # Errors
    /// Fails when they cannot be written.
    pub fn change_contents(
        &mut self,
        before: &ScreenContents,
        after: &ScreenContents,
    ) -> Result<(), EditorError> {
        let changes = difference(&Table::try_from(before)?, &Table::try_from(after)?);
        if !changes.is_empty() {
            let changes = Table::from_iter([(CONTENTS_FIELD.to_owned(), Value::Table(changes))]);
            compose(&mut self.table, changes);
        }
        Ok(())
    }

    /// Writes the file, or takes it away when nothing is said any more.
    ///
    /// # Errors
    /// Fails when the file cannot be written.
    pub fn write(self) -> Result<(), EditorError> {
        if !self.table.is_empty() {
            let text = table_text(self.text.as_deref().unwrap_or_default(), &self.table)?;
            write_file(&self.path, &text)?;
        } else if self.text.is_some() {
            let path = self.path;
            fs::remove_file(&path).map_err(|source| SettingsError::Unwritable { path, source })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::asset::AssetReference;
    use capsule_content::definition::contents::{AddedPiece, LayerPlace, ScreenGoal, ShownThing};
    use capsule_content::layer::{merge, typed_table};

    use super::*;

    fn folder(name: &str) -> DefinitionFolder {
        let name = format!("capsule_screen_file_{name}_{}", std::process::id());
        DefinitionFolder(std::env::temp_dir().join(name))
    }

    fn gear() -> AddedPiece {
        let shows = ShownThing::Picture(AssetReference::whole(
            "pictures/gear.png".to_owned().try_into().expect("a file"),
        ));
        AddedPiece {
            place: Some([10.0, -20.0, 0.0]),
            ..AddedPiece::new(LayerPlace::OfScript(0), shows)
        }
    }

    /// The contents a screen has once a folder completes those it has without it.
    fn read(folder: &DefinitionFolder, screen: &DefinitionId, below: &ScreenContents) -> ScreenContents {
        let file = ScreenFile::read(folder, screen).expect("a valid file");
        let mut table = Table::try_from(below).expect("a table");
        if let Some(Value::Table(changes)) = file.table.get(CONTENTS_FIELD) {
            merge(&mut table, changes.clone());
        }
        typed_table(table).expect("valid contents")
    }

    #[test]
    fn what_changes_in_the_contents_is_written_and_read_again() {
        let folder = folder("contents");
        let title: DefinitionId = "title".parse().expect("a name");
        let below = ScreenContents {
            pieces: [("wheel".to_owned(), gear())].into(),
            ..ScreenContents::default()
        };
        let mut written = below.clone();
        let mut change = |change: &mut dyn FnMut(&mut ScreenContents)| {
            let mut after = written.clone();
            change(&mut after);
            let mut file = ScreenFile::read(&folder, &title).expect("a valid file");
            assert!(!file.is_whole());
            file.change_contents(&written, &after).expect("a change");
            file.write().expect("a file");
            assert_eq!(read(&folder, &title, &below), after);
            written = after;
        };
        change(&mut |contents| {
            contents.pieces.insert("gear".to_owned(), gear());
            contents.back = Some(ScreenGoal::Close);
        });
        change(&mut |contents| {
            let gear = contents.pieces.get_mut("gear").expect("the gear");
            gear.place = None;
            gear.turn = Some([0.0, 90.0, 0.0]);
            gear.shows = ShownThing::Text {
                style: "titles".parse().expect("a name"),
                words: Default::default(),
            };
        });
        change(&mut |contents| {
            contents.pieces.clear();
            contents.back = None;
        });
        fs::remove_dir_all(&folder.0).expect("a folder that can be removed");
    }

    #[test]
    fn a_file_that_says_nothing_goes_away() {
        let folder = folder("empty");
        let garage: DefinitionId = "garage".parse().expect("a name");
        let read = || ScreenFile::read(&folder, &garage).expect("a valid file");
        read().write().expect("nothing to write");
        assert!(!read().is_there());
        let mut file = read();
        file.set(BASE_FIELD, "blank");
        file.write().expect("a file");
        assert!(read().is_there() && read().is_whole());
        let mut file = read();
        file.table.clear();
        file.write().expect("a file that goes away");
        assert!(!read().is_there());
        fs::remove_dir_all(&folder.0).expect("a folder that can be removed");
    }
}
