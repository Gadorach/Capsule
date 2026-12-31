use std::fs;
use std::io;
use std::path::PathBuf;

use capsule_network::account::{AccountKey, PlayerName};
use serde::{Deserialize, Serialize};

use super::SettingsError;
use super::text_file::{read_file, write_text};

/// The account a computer uses to be online.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredAccount {
    /// Its name.
    pub name: PlayerName,
    /// What proves that the player is there, from which nobody finds the password.
    pub key: AccountKey,
}

/// TOML file of that account, which is missing as long as the player uses none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountFile {
    path: PathBuf,
}

impl AccountFile {
    /// The given file.
    pub(super) const fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Reads the account.
    ///
    /// # Errors
    /// Fails when the file is unreadable or not valid.
    pub fn read(&self) -> Result<Option<StoredAccount>, SettingsError> {
        let Some(text) = read_file(&self.path)? else {
            return Ok(None);
        };
        let account = toml::from_str(&text).map_err(|source| SettingsError::Invalid {
            path: self.path.clone(),
            source: Box::new(source),
        })?;
        Ok(Some(account))
    }

    /// Writes the account.
    ///
    /// # Errors
    /// Fails when the file cannot be written.
    pub fn write(&self, account: &StoredAccount) -> Result<(), SettingsError> {
        write_text(&self.path, account)
    }

    /// Forgets the account.
    ///
    /// # Errors
    /// Fails when the file cannot be removed.
    pub fn forget(&self) -> Result<(), SettingsError> {
        match fs::remove_file(&self.path) {
            Err(source) if source.kind() != io::ErrorKind::NotFound => Err(SettingsError::Unwritable {
                path: self.path.clone(),
                source,
            }),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_is_read_again_until_it_is_forgotten() {
        let folder = std::env::temp_dir().join(format!("capsule_account_{}", std::process::id()));
        let file = AccountFile::new(folder.join("account.toml"));
        assert_eq!(file.read().expect("no file"), None);
        let name: PlayerName = "Kou 64".parse().expect("a name");
        let password = "a long password".parse().expect("a password");
        let key = AccountKey::new(&name, &password).expect("a key");
        let account = StoredAccount { name, key };
        file.write(&account).expect("a written file");
        let text = read_file(&file.path).expect("a readable file").expect("a file");
        assert!(!text.contains("a long password"));
        assert_eq!(file.read().expect("a valid file"), Some(account));
        file.forget().expect("a removed file");
        file.forget().expect("nothing to remove");
        assert_eq!(file.read().expect("no file"), None);
        fs::remove_dir(&folder).expect("an empty folder");
    }
}
