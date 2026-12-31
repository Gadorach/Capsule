use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};

use capsule_network::service::TournamentName;
use iroh::SecretKey;
use serde::de::DeserializeOwned;

use super::{ServerSettings, SettingsError, TournamentPlan};

const SETTINGS_FILE: &str = "server.toml";
const KEY_FILE: &str = "server.key";
const STORE_FILE: &str = "players.redb";
const TOURNAMENTS_FOLDER: &str = "tournaments";
const PRIZES_FOLDER: &str = "prizes";
const GIFTS_FOLDER: &str = "mods";
const UPDATES_FOLDER: &str = "updates";
/// The file of the tournament that is there the first time.
const USUAL_TOURNAMENT: &str = "express.toml";
const TOURNAMENT_EXTENSION: &str = "toml";
/// The rights of a file that only its owner reads and writes.
#[cfg(unix)]
const OWNER_ONLY: u32 = 0o600;

/// The folder where the server keeps everything it has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataFolder(PathBuf);

impl DataFolder {
    /// Uses a folder, in which what the owner can change is written the first time.
    ///
    /// # Errors
    /// Fails when the folder cannot be written in.
    pub fn open(path: PathBuf) -> Result<Self, SettingsError> {
        let folder = Self(path);
        fs::create_dir_all(&folder.0).map_err(|source| unwritable(&folder.0, source))?;
        let settings = folder.0.join(SETTINGS_FILE);
        if !settings.exists() {
            fs::write(&settings, ServerSettings::USUAL).map_err(|source| unwritable(&settings, source))?;
        }
        let tournaments = folder.0.join(TOURNAMENTS_FOLDER);
        if !tournaments.exists() {
            let usual = tournaments.join(USUAL_TOURNAMENT);
            fs::create_dir_all(&tournaments)
                .and_then(|()| fs::write(&usual, TournamentPlan::USUAL))
                .map_err(|source| unwritable(&usual, source))?;
        }
        for given in [folder.prizes(), folder.gifts()] {
            fs::create_dir_all(&given).map_err(|source| unwritable(&given, source))?;
        }
        Ok(folder)
    }

    /// What the owner has chosen.
    ///
    /// # Errors
    /// Fails when the file cannot be read or is not valid.
    pub fn settings(&self) -> Result<ServerSettings, SettingsError> {
        read(&self.0.join(SETTINGS_FILE))
    }

    /// The tournaments of the owner, by the names of their files.
    ///
    /// # Errors
    /// Fails when one of them cannot be read or is not valid.
    pub fn tournaments(&self) -> Result<BTreeMap<TournamentName, TournamentPlan>, SettingsError> {
        let folder = self.0.join(TOURNAMENTS_FOLDER);
        let entries = fs::read_dir(&folder).map_err(|source| unreadable(&folder, source))?;
        let mut plans = BTreeMap::new();
        for entry in entries {
            let path = entry.map_err(|source| unreadable(&folder, source))?.path();
            if path.extension() != Some(OsStr::new(TOURNAMENT_EXTENSION)) {
                continue;
            }
            let name = path.file_stem().unwrap_or_default().to_string_lossy().parse();
            let name = name.map_err(|source| SettingsError::Name {
                path: path.clone(),
                source,
            })?;
            let plan: TournamentPlan = read(&path)?;
            if !plan.is_right() {
                return Err(SettingsError::Tournament { path });
            }
            plans.insert(name, plan);
        }
        Ok(plans)
    }

    /// What proves to the players that this is the server, which is made the first time.
    ///
    /// # Errors
    /// Fails when the file cannot be read or written, or when it is damaged.
    pub fn key(&self) -> Result<SecretKey, SettingsError> {
        let path = self.0.join(KEY_FILE);
        match fs::read(&path) {
            Ok(bytes) => {
                let bytes: [u8; 32] = bytes.try_into().map_err(|_| SettingsError::Key { path })?;
                Ok(SecretKey::from_bytes(&bytes))
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let key = SecretKey::generate();
                write_secret(&path, &key.to_bytes()).map_err(|source| unwritable(&path, source))?;
                Ok(key)
            }
            Err(source) => Err(unreadable(&path, source)),
        }
    }

    /// The file of the players.
    #[must_use]
    pub fn store(&self) -> PathBuf {
        self.0.join(STORE_FILE)
    }

    /// The folder of what the tournaments give.
    #[must_use]
    pub fn prizes(&self) -> PathBuf {
        self.0.join(PRIZES_FOLDER)
    }

    /// The folder of the mods that everybody has.
    #[must_use]
    pub fn gifts(&self) -> PathBuf {
        self.0.join(GIFTS_FOLDER)
    }

    /// The folder of the releases of the game.
    #[must_use]
    pub fn updates(&self) -> PathBuf {
        self.0.join(UPDATES_FOLDER)
    }
}

/// Writes a new file that only the owner of the server can read, where the system has such files.
fn write_secret(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(OWNER_ONLY);
    options.open(path)?.write_all(bytes)
}

fn read<T: DeserializeOwned>(path: &Path) -> Result<T, SettingsError> {
    let text = fs::read_to_string(path).map_err(|source| unreadable(path, source))?;
    toml::from_str(&text).map_err(|source| SettingsError::Invalid {
        path: path.to_owned(),
        source: Box::new(source),
    })
}

fn unreadable(path: &Path, source: io::Error) -> SettingsError {
    SettingsError::Unreadable {
        path: path.to_owned(),
        source,
    }
}

fn unwritable(path: &Path, source: io::Error) -> SettingsError {
    SettingsError::Unwritable {
        path: path.to_owned(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_keeps_the_key_and_what_the_owner_has_changed() {
        let path = std::env::temp_dir().join(format!("capsule_server_{}", std::process::id()));
        let folder = DataFolder::open(path.clone()).expect("a folder");
        let key = folder.key().expect("a new key");
        assert_eq!(folder.tournaments().expect("the usual one").len(), 1);
        let chosen = ServerSettings::USUAL.replace("first = 1000", "first = 1500");
        fs::write(path.join(SETTINGS_FILE), chosen).expect("a file");
        fs::remove_file(path.join(TOURNAMENTS_FOLDER).join(USUAL_TOURNAMENT)).expect("a file");

        let folder = DataFolder::open(path.clone()).expect("the same folder");
        assert_eq!(folder.key().expect("the same key").to_bytes(), key.to_bytes());
        assert_eq!(folder.settings().expect("the settings").ranking.first, 1500);
        assert!(folder.tournaments().expect("none").is_empty());
        fs::write(path.join(TOURNAMENTS_FOLDER).join("Bad name.toml"), "").expect("a file");
        assert!(matches!(folder.tournaments(), Err(SettingsError::Name { .. })));
        fs::write(path.join(KEY_FILE), "short").expect("a file");
        assert!(matches!(folder.key(), Err(SettingsError::Key { .. })));
        fs::remove_dir_all(path).expect("the folder of the test");
    }
}
