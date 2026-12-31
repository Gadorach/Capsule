use std::path::PathBuf;

use directories::ProjectDirs;

use super::{AccountFile, GiftFolder, SaveFiles, SettingsError};

const APPLICATION: &str = "Capsule";
const SETTINGS_FILE: &str = "settings.toml";
const ACCOUNT_FILE: &str = "account.toml";
const FRIENDS_FOLDER: &str = "friends";
const CONTROLS_FILE: &str = "controls.toml";
const LOG_FILE: &str = "capsule.log";
const MODIFICATIONS_FOLDER: &str = "mods";
const GIFTS_FOLDER: &str = "server_mods";

/// Folder of the files the player owns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserFolder(PathBuf);

impl UserFolder {
    /// The given folder, or else the one the system reserves for the settings of the game.
    ///
    /// # Errors
    /// Fails when the system reserves none.
    pub fn new(folder: Option<PathBuf>) -> Result<Self, SettingsError> {
        let usual = || ProjectDirs::from("", "", APPLICATION).map(|folders| folders.config_dir().to_owned());
        folder.or_else(usual).map(Self).ok_or(SettingsError::NoFolder)
    }

    /// The settings.
    pub fn settings(&self) -> PathBuf {
        self.0.join(SETTINGS_FILE)
    }

    /// The account the player uses to be online.
    pub fn account(&self) -> AccountFile {
        AccountFile::new(self.0.join(ACCOUNT_FILE))
    }

    /// The friends of each account.
    pub fn friends(&self) -> PathBuf {
        self.0.join(FRIENDS_FOLDER)
    }

    /// What the player keeps from the screens, and what somebody who trades with the player does.
    pub fn saves(&self) -> SaveFiles {
        SaveFiles::new(self.0.clone())
    }

    /// The mods the player makes.
    pub fn modifications(&self) -> PathBuf {
        self.0.join(MODIFICATIONS_FOLDER)
    }

    /// The mods that the server gives to everybody.
    pub fn gifts(&self) -> GiftFolder {
        GiftFolder::new(self.0.join(GIFTS_FOLDER))
    }

    /// What happened since the last start.
    pub fn log(&self) -> PathBuf {
        self.0.join(LOG_FILE)
    }

    /// Keys and buttons the player prefers to the usual ones.
    pub fn controls(&self) -> PathBuf {
        self.0.join(CONTROLS_FILE)
    }
}
