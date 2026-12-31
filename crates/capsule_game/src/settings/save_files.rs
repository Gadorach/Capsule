use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;

use capsule_screen::saved::{PlayerSaves, SaveNumber, SaveSlot, SavedSlots};

use super::{SaveFile, SettingsError};

const FIRST_FILE: &str = "save.json";
/// What the names of the files of the next saves have around their number.
const NEXT_FILES: [&str; 2] = ["save_", ".json"];
const GUEST_FILE: &str = "save_b.json";

/// Files of the saves of the player, and of the one of somebody who trades with the player.
///
/// The latter exists only once somebody has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveFiles {
    folder: PathBuf,
}

impl SaveFiles {
    /// The files of a folder, which may not exist yet.
    pub(super) const fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// Reads every save, `chosen` being the one that is played with. Each of them is empty before it is first written.
    ///
    /// # Errors
    /// Fails when a file is unreadable or not valid, so that nothing is ever written over it.
    pub fn read(&self, chosen: SaveNumber) -> Result<SavedSlots, SettingsError> {
        let mut saves = BTreeMap::new();
        for number in self.numbers()? {
            saves.insert(number, self.player(number).read()?);
        }
        Ok(SavedSlots {
            player: PlayerSaves::new(saves, chosen),
            guest: self.guest().read()?,
            ..SavedSlots::default()
        })
    }

    /// Writes the save that is played with, or the one of the guest.
    ///
    /// Those of the others who have come to play stay on their own computers.
    ///
    /// # Errors
    /// Fails when the file cannot be written.
    pub fn write(&self, saved: &SavedSlots, slot: SaveSlot) -> Result<(), SettingsError> {
        let file = match slot {
            SaveSlot::Player => self.player(saved.player.number()),
            SaveSlot::Guest => self.guest(),
            SaveSlot::Other(_) => return Ok(()),
        };
        file.write(&saved.slot(slot))
    }

    fn player(&self, number: SaveNumber) -> SaveFile {
        SaveFile::new(self.folder.join(file_name(number)))
    }

    fn guest(&self) -> SaveFile {
        SaveFile::new(self.folder.join(GUEST_FILE))
    }

    /// The saves of the player that have a file.
    fn numbers(&self) -> Result<Vec<SaveNumber>, SettingsError> {
        let unreadable = |source| SettingsError::Unreadable {
            path: self.folder.clone(),
            source,
        };
        let files = match self.folder.read_dir() {
            Ok(files) => files,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(source) => return Err(unreadable(source)),
        };
        let mut numbers = Vec::new();
        for file in files {
            let name = file.map_err(unreadable)?.file_name();
            numbers.extend(name.to_str().and_then(number_of));
        }
        Ok(numbers)
    }
}

fn file_name(number: SaveNumber) -> String {
    if number == SaveNumber::FIRST {
        return FIRST_FILE.to_owned();
    }
    let [before, after] = NEXT_FILES;
    format!("{before}{number}{after}")
}

/// Which save of the player a file has, if any.
fn number_of(name: &str) -> Option<SaveNumber> {
    if name == FIRST_FILE {
        return Some(SaveNumber::FIRST);
    }
    let [before, after] = NEXT_FILES;
    let number = name.strip_prefix(before)?.strip_suffix(after)?.parse().ok()?;
    // Another way to write the same number is not a file of the game.
    (file_name(number) == name).then_some(number)
}

#[cfg(test)]
mod tests {
    use rhai::INT;

    use super::super::UserFolder;
    use super::*;

    fn files(name: &str) -> (SaveFiles, PathBuf) {
        let folder = std::env::temp_dir().join(format!("capsule_{name}_{}", std::process::id()));
        let user = UserFolder::new(Some(folder.clone())).unwrap();
        (user.saves(), folder)
    }

    #[test]
    fn a_save_is_written_without_the_other_one() {
        let (files, folder) = files("guest");
        let saved = SavedSlots::default();
        saved.guest.set("money".to_owned(), INT::from(3).into());
        files.write(&saved, SaveSlot::Guest).unwrap();
        let read = files.read(SaveNumber::FIRST).unwrap();
        let count = std::fs::read_dir(&folder).unwrap().count();
        std::fs::remove_dir_all(folder).unwrap();
        assert_eq!(count, 1);
        assert!(read.player.chosen().get("money").is_none());
        assert_eq!(read.guest.get("money").unwrap().as_int(), Ok(3));
    }

    #[test]
    fn each_save_of_the_player_has_its_file() {
        let (files, folder) = files("saves");
        let second = SaveNumber::try_from(2).unwrap();
        let saved = files.read(second).unwrap();
        saved.player.chosen().set("money".to_owned(), INT::from(5).into());
        files.write(&saved, SaveSlot::Player).unwrap();
        let read = files.read(SaveNumber::FIRST).unwrap();
        let is_there = folder.join("save_2.json").exists();
        std::fs::remove_dir_all(folder).unwrap();
        assert!(is_there);
        assert!(read.player.chosen().get("money").is_none());
        let money = read.player.numbered(second).unwrap().get("money").unwrap();
        assert_eq!(money.as_int(), Ok(5));
    }

    #[test]
    fn the_names_of_the_files_give_their_numbers() {
        assert_eq!(number_of("save.json"), Some(SaveNumber::FIRST));
        assert_eq!(number_of("save_12.json"), SaveNumber::try_from(12).ok());
        for name in ["save_1.json", "save_02.json", "save_b.json", "settings.toml"] {
            assert_eq!(number_of(name), None, "{name}");
        }
    }
}
