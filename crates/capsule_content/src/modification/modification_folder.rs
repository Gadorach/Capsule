use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tracing::warn;

use super::{ModificationError, ModificationManifest, ModificationRole};

const SCRIPTS_FOLDER: &str = "scripts";
const SCRIPT_EXTENSION: &str = "rhai";
/// Folder of the modes of the games that several computers play, next to what lets them play together.
const MODES_FOLDER: &str = "modes";

/// A mod and the folder it is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Modification {
    /// Folder of the mod.
    pub folder: PathBuf,
    /// What the mod says about itself.
    pub manifest: ModificationManifest,
    /// What it is for the game.
    pub role: ModificationRole,
}

impl Modification {
    /// File in which a mod tells about itself.
    pub const MANIFEST_FILE: &str = "mod.toml";
    /// Folder of the definitions of a mod.
    pub const DEFINITIONS_FOLDER: &str = "content";
    /// Folder of the files of a mod that take the place of those of the disc or are added to them.
    pub const ASSETS_FOLDER: &str = "assets";

    /// Finds everything that adds something to the game: what lets several computers play together, with its modes, and the mods of some folders.
    ///
    /// A mod that has the name of a part of the game is left aside.
    ///
    /// # Errors
    /// Fails when a manifest is unreadable or not valid.
    pub fn find_all(multiplayer: &Path, folders: &[PathBuf]) -> Result<Vec<Self>, ModificationError> {
        let mut found = Vec::new();
        if let Some(own) = Self::read(multiplayer.to_owned(), ModificationRole::Multiplayer)? {
            found.push(own);
            found.extend(Self::find_as(
                &multiplayer.join(MODES_FOLDER),
                ModificationRole::SharedMode,
            )?);
        }
        let parts: BTreeSet<_> = found.iter().map(|part| part.manifest.id.clone()).collect();
        for folder in folders {
            let mods = Self::find(folder)?.into_iter();
            found.extend(mods.filter(|own| {
                let is_part = parts.contains(&own.manifest.id);
                if is_part {
                    warn!(folder = %own.folder.display(), "left aside: the game has this mod itself");
                }
                !is_part
            }));
        }
        Ok(found)
    }

    /// Whether the player turns it on or off.
    #[must_use]
    pub fn is_choice(&self) -> bool {
        self.role != ModificationRole::Multiplayer
    }

    /// Finds the mods of a folder: its sub-folders that have a manifest.
    ///
    /// # Errors
    /// Fails when a manifest is unreadable or not valid.
    pub fn find(folder: &Path) -> Result<Vec<Self>, ModificationError> {
        Self::find_as(folder, ModificationRole::Added)
    }

    fn find_as(folder: &Path, role: ModificationRole) -> Result<Vec<Self>, ModificationError> {
        let entries = match fs::read_dir(folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(unreadable(folder, error)),
        };
        let mut modifications = Vec::new();
        for entry in entries {
            let folder = entry.map_err(|error| unreadable(folder, error))?.path();
            if !folder.is_dir() {
                continue;
            }
            match Self::read(folder.clone(), role)? {
                Some(modification) => modifications.push(modification),
                None => {
                    warn!(folder = %folder.display(), "not a mod: it has no `{}`", Self::MANIFEST_FILE);
                }
            }
        }
        Ok(modifications)
    }

    /// Reads the mod of a folder, or nothing when it has no manifest.
    fn read(folder: PathBuf, role: ModificationRole) -> Result<Option<Self>, ModificationError> {
        let path = folder.join(Self::MANIFEST_FILE);
        if !path.is_file() {
            return Ok(None);
        }
        let text = fs::read_to_string(&path).map_err(|error| unreadable(&path, error))?;
        let manifest = toml::from_str(&text).map_err(|source| ModificationError::InvalidManifest {
            path,
            source: Box::new(source),
        })?;
        Ok(Some(Self {
            folder,
            manifest,
            role,
        }))
    }

    /// Folder of the definitions, if the mod has any.
    #[must_use]
    pub fn definitions_folder(&self) -> Option<PathBuf> {
        self.existing_folder(Self::DEFINITIONS_FOLDER)
    }

    /// Folder of the assets, if the mod has any.
    #[must_use]
    pub fn assets_folder(&self) -> Option<PathBuf> {
        self.existing_folder(Self::ASSETS_FOLDER)
    }

    /// Scripts of the mod, in alphabetical order.
    ///
    /// # Errors
    /// Fails when the folder of the scripts is unreadable.
    pub fn scripts(&self) -> Result<Vec<PathBuf>, ModificationError> {
        let Some(folder) = self.existing_folder(SCRIPTS_FOLDER) else {
            return Ok(Vec::new());
        };
        let unreadable = |source| ModificationError::Unreadable {
            path: folder.clone(),
            source,
        };
        let mut scripts = fs::read_dir(&folder)
            .map_err(unreadable)?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(unreadable)?;
        scripts.retain(|path| path.extension() == Some(OsStr::new(SCRIPT_EXTENSION)));
        scripts.sort();
        Ok(scripts)
    }

    fn existing_folder(&self, name: &str) -> Option<PathBuf> {
        Some(self.folder.join(name)).filter(|folder| folder.is_dir())
    }
}

fn unreadable(path: &Path, source: io::Error) -> ModificationError {
    ModificationError::Unreadable {
        path: path.to_owned(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mod_that_comes_with_the_game_has_a_manifest() {
        for name in ["mods", "server_mods", "content/multiplayer/modes"] {
            let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(name);
            let folders = fs::read_dir(&folder).expect("the mods of the game");
            let folders = folders.filter(|entry| entry.as_ref().is_ok_and(|entry| entry.path().is_dir()));
            let found = Modification::find(&folder).expect("valid manifests");
            assert_eq!(found.len(), folders.count(), "{name}");
        }
    }

    #[test]
    fn the_parts_of_the_game_keep_their_names() {
        let folder = std::env::temp_dir().join(format!("capsule_parts_{}", std::process::id()));
        for (path, id) in [
            ("multiplayer", "online"),
            ("multiplayer/modes/coop", "coop"),
            ("mods/coop", "coop"),
            ("mods/wide", "wide"),
        ] {
            let folder = folder.join(path);
            fs::create_dir_all(&folder).expect("a folder");
            let manifest = format!("id = '{id}'\nname = '{id}'\nversion = '1.0'");
            fs::write(folder.join(Modification::MANIFEST_FILE), manifest).expect("a file");
        }
        let find = |part: &str| {
            let found = Modification::find_all(&folder.join(part), &[folder.join("mods")]);
            let mut found: Vec<_> = found
                .expect("valid manifests")
                .into_iter()
                .map(|one| (one.manifest.id.to_string(), one.role))
                .collect();
            found.sort_by(|one, other| one.0.cmp(&other.0));
            found
        };
        let expected = [
            ("coop", ModificationRole::SharedMode),
            ("online", ModificationRole::Multiplayer),
            ("wide", ModificationRole::Added),
        ];
        assert_eq!(
            find("multiplayer"),
            expected.map(|(id, role)| (id.to_owned(), role))
        );
        let expected = ["coop", "wide"].map(|id| (id.to_owned(), ModificationRole::Added));
        assert_eq!(find("none"), expected);
        fs::remove_dir_all(&folder).expect("the folder of the test");
    }
}
