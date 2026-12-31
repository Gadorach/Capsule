use std::fs;
use std::path::{Path, PathBuf};

use capsule_authoring::writing::table_text;
use capsule_content::asset::{AssetFolder, AssetName, AssetOrigin};
use capsule_content::definition::common::{DefinitionId, DisplayedText};
use capsule_content::layer::typed_text;
use capsule_content::modification::{Modification, ModificationManifest, ModificationRole, ModificationSet};
use toml::Table;

use super::picture_files::identifier;
use super::{DefinitionFolder, EditorError};
use crate::settings::{SettingsError, read_file, write_file};

/// Version of a mod the editor makes.
const FIRST_VERSION: &str = "1.0.0";
/// Number of the second file whose name is wanted by another one.
const SECOND_FILE: u32 = 2;
/// What parts the name of a file from its extension.
const EXTENSION: char = '.';

/// The mod that receives the pictures and the music of the player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditedMod(Modification);

impl EditedMod {
    /// The mod of a name among those of a folder, which may not exist yet.
    ///
    /// # Errors
    /// Fails when no identifier can be made of the name, or when a mod of another folder has it.
    pub fn named(name: &str, folder: &Path, known: &ModificationSet) -> Result<Self, EditorError> {
        let name = name.trim();
        let id =
            Some(identifier(name)).filter(|id| id.contains(|letter: char| letter.is_ascii_alphanumeric()));
        let id = id.and_then(|id| DefinitionId::try_from(id).ok());
        let id = id.ok_or_else(|| EditorError::Name {
            name: name.to_owned(),
        })?;
        let folder = folder.join(id.as_str());
        let mut known = known.loaded.iter().chain(&known.idle);
        match known.find(|known| known.manifest.id == id) {
            Some(known) if known.folder == folder => return Ok(Self(known.clone())),
            Some(_) => return Err(EditorError::TakenName { id }),
            None => {}
        }
        Ok(Self(Modification {
            folder,
            manifest: ModificationManifest {
                name: DisplayedText::Common(name.to_owned()),
                ..ModificationManifest::new(id, FIRST_VERSION)
            },
            role: ModificationRole::Added,
        }))
    }

    /// A mod that is already there.
    pub const fn of(modification: Modification) -> Self {
        Self(modification)
    }

    /// Its displayed name in the first of some languages that has one.
    pub fn name(&self, languages: &[String]) -> &str {
        let languages = languages.iter().map(String::as_str);
        self.0.manifest.name.in_languages(languages)
    }

    /// Its identifier.
    pub const fn id(&self) -> &DefinitionId {
        &self.0.manifest.id
    }

    /// Whether it is among the mods of the player.
    pub fn exists(&self) -> bool {
        self.0.folder.join(Modification::MANIFEST_FILE).is_file()
    }

    /// Makes the mod if it does not exist.
    ///
    /// # Errors
    /// Fails when the mod cannot be written.
    pub fn make(&self) -> Result<(), EditorError> {
        if !self.exists() {
            let manifest = self.0.folder.join(Modification::MANIFEST_FILE);
            write_file(&manifest, &table_text("", &Table::try_from(&self.0.manifest)?)?)?;
        }
        Ok(())
    }

    /// Makes the mod come after others, so that what it changes in theirs is kept.
    ///
    /// Those that say they come after it stay there.
    ///
    /// # Errors
    /// Fails when the mod cannot be read or written.
    pub fn come_after<'a>(
        &self,
        others: impl IntoIterator<Item = &'a DefinitionId>,
        known: &ModificationSet,
    ) -> Result<(), EditorError> {
        self.make()?;
        let path = self.0.folder.join(Modification::MANIFEST_FILE);
        let text = read_file(&path)?.unwrap_or_default();
        let mut manifest: ModificationManifest =
            typed_text(&text).map_err(|source| SettingsError::Invalid {
                path: path.clone(),
                source: Box::new(source),
            })?;
        let mut is_changed = false;
        for other in others {
            let mut before = manifest.requires.iter().chain(&manifest.load_after);
            if other != self.id() && !before.any(|id| id == other) && !known.comes_after(other, self.id()) {
                manifest.load_after.push(other.clone());
                is_changed = true;
            }
        }
        if is_changed {
            write_file(&path, &table_text(&text, &Table::try_from(&manifest)?)?)?;
        }
        Ok(())
    }

    /// Makes the mod if it does not exist, and gives its definitions.
    ///
    /// # Errors
    /// Fails when the mod cannot be written.
    pub fn open(&self) -> Result<DefinitionFolder, EditorError> {
        self.make()?;
        Ok(definitions_of(&self.0))
    }

    /// Its definitions, whether it exists or not.
    pub fn definitions(&self) -> DefinitionFolder {
        definitions_of(&self.0)
    }

    /// The folder of its files.
    pub fn assets(&self) -> PathBuf {
        self.0.folder.join(Modification::ASSETS_FOLDER)
    }

    /// Its files, as the game looks for them.
    pub fn asset_folder(&self) -> AssetFolder {
        AssetFolder {
            owner: AssetOrigin::Modification(self.id().clone()),
            folder: self.assets().into(),
        }
    }

    /// Copies a file of the player into a folder of the mod, where it replaces the one of the same name, and gives its
    /// name there.
    ///
    /// # Errors
    /// Fails when the file cannot be copied.
    pub fn keep(&self, path: &Path, folder: &str, stem: &str) -> Result<AssetName, EditorError> {
        let name = asset_name(path, folder, stem)?;
        self.copy(path, &name)?;
        Ok(name)
    }

    fn copy(&self, path: &Path, name: &AssetName) -> Result<(), EditorError> {
        let copy = self.assets().join(name.as_str());
        if copy == path {
            return Ok(());
        }
        let folder: PathBuf = copy.parent().unwrap_or(&self.0.folder).to_owned();
        fs::create_dir_all(folder)
            .and_then(|()| fs::copy(path, &copy))
            .map_err(|source| EditorError::Copy {
                path: path.to_owned(),
                source,
            })?;
        Ok(())
    }

    /// Copies a file of the player into a folder of the mod, beside those that already have the name that is wanted,
    /// and gives its name there.
    ///
    /// # Errors
    /// Fails when the file cannot be read or copied.
    pub fn add(&self, path: &Path, folder: &str, stem: &str) -> Result<AssetName, EditorError> {
        let wanted = asset_name(path, folder, stem)?;
        let name = self.free_name(&wanted, |name| self.is_free(path, name))?;
        self.copy(path, &name)?;
        Ok(name)
    }

    /// The name of a file of the mod, or the first of those with a number that is free when it is not.
    ///
    /// # Errors
    /// Fails when `is_free` does.
    pub fn free_name(
        &self,
        wanted: &AssetName,
        is_free: impl Fn(&AssetName) -> Result<bool, EditorError>,
    ) -> Result<AssetName, EditorError> {
        let (stem, extension) = match wanted.as_str().rsplit_once(EXTENSION) {
            Some((stem, extension)) => (stem, format!("{EXTENSION}{extension}")),
            None => (wanted.as_str(), String::new()),
        };
        let mut name = wanted.clone();
        let mut number = SECOND_FILE;
        while !is_free(&name)? {
            name = AssetName::try_from(format!("{stem}_{number}{extension}"))?;
            number += 1;
        }
        Ok(name)
    }

    /// Whether a file of the player can be copied under a name without losing another one.
    fn is_free(&self, path: &Path, name: &AssetName) -> Result<bool, EditorError> {
        let copy = self.assets().join(name.as_str());
        if !copy.exists() || copy == path {
            return Ok(true);
        }
        let contents = fs::read(copy).and_then(|copy| Ok(copy == fs::read(path)?));
        contents.map_err(|source| EditorError::Copy {
            path: path.to_owned(),
            source,
        })
    }
}

/// The name of the copy of a file of the player among the files of a mod.
fn asset_name(path: &Path, folder: &str, stem: &str) -> Result<AssetName, EditorError> {
    let extension = path.extension().and_then(|extension| extension.to_str());
    let file = extension.map_or_else(|| stem.to_owned(), |extension| format!("{stem}.{extension}"));
    Ok(AssetName::try_from(format!("{folder}/{file}"))?)
}

/// The definitions of a mod.
pub fn definitions_of(modification: &Modification) -> DefinitionFolder {
    DefinitionFolder(modification.folder.join(Modification::DEFINITIONS_FOLDER))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mod_comes_after_those_it_changes() {
        let folder = std::env::temp_dir().join(format!("capsule_mod_order_{}", std::process::id()));
        let id = |id: &str| id.parse::<DefinitionId>().expect("a name");
        let mut later = ModificationManifest::new(id("later"), FIRST_VERSION);
        later.load_after.push(id("mine"));
        let known = ModificationSet {
            loaded: vec![Modification {
                role: ModificationRole::Added,
                folder: folder.join("later"),
                manifest: later,
            }],
            idle: Vec::new(),
        };
        let mine = EditedMod::named("Mine", &folder, &known).expect("a mod");
        let load_after = || {
            let found = Modification::find(&folder).expect("the mods");
            found[0].manifest.load_after.clone()
        };
        mine.come_after(&[id("mine"), id("later"), id("online")], &known)
            .expect("a mod that is written");
        assert_eq!(load_after(), [id("online")]);
        mine.come_after(&[id("online"), id("modes")], &known)
            .expect("a mod that is written");
        assert_eq!(load_after(), [id("online"), id("modes")]);
        fs::remove_dir_all(&folder).expect("a folder that can be removed");
    }

    #[test]
    fn a_file_that_is_added_never_replaces_another() {
        let folder = std::env::temp_dir().join("capsule tests/added files");
        if folder.is_dir() {
            fs::remove_dir_all(&folder).expect("the folder of the last time");
        }
        fs::create_dir_all(&folder).expect("a folder");
        let modification = EditedMod::named("Mine", &folder, &ModificationSet::default()).expect("a mod");
        let add = |content: &str| {
            let path = folder.join("photo.png");
            fs::write(&path, content).expect("a file of the player");
            let name = modification
                .add(&path, "commanders", "rival_face")
                .expect("a copy");
            let copy = fs::read_to_string(modification.assets().join(name.as_str()));
            assert_eq!(copy.expect("the copy is there"), content);
            name.to_string()
        };
        assert_eq!(add("first"), "commanders/rival_face.png");
        assert_eq!(add("second"), "commanders/rival_face_2.png");
        assert_eq!(add("third"), "commanders/rival_face_3.png");
        // One that is already there is not copied again.
        assert_eq!(add("second"), "commanders/rival_face_2.png");
        assert_eq!(add("first"), "commanders/rival_face.png");
    }
}
