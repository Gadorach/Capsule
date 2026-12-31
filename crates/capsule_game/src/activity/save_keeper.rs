use capsule_screen::saved::{SaveNumber, SaveSlot, SavedSlots};

use crate::settings::{SaveFiles, SettingsError};

/// Brings what a shared game changes back to the save of the player who has invited the others.
#[derive(Debug, Clone)]
pub struct SaveKeeper {
    own: SavedSlots,
    files: Option<SaveFiles>,
    /// The parts of the save the others know, which are the only ones that come back.
    parts: Vec<String>,
}

impl SaveKeeper {
    /// Changes some parts of the save that is played with, in its file too when there is one.
    pub const fn new(own: SavedSlots, files: Option<SaveFiles>, parts: Vec<String>) -> Self {
        Self { own, files, parts }
    }

    /// Keeps what the shared game has now.
    ///
    /// Another save chosen during that game is not the one of the player, and changes nothing.
    ///
    /// # Errors
    /// Fails when the file cannot be written.
    pub fn keep(&self, shared: &SavedSlots) -> Result<(), SettingsError> {
        if shared.player.number() != SaveNumber::FIRST {
            return Ok(());
        }
        let (theirs, own) = (shared.player.chosen(), self.own.player.chosen());
        for name in &self.parts {
            if let Some(part) = theirs.get(name) {
                own.set(name.clone(), part.flatten_clone());
            }
        }
        self.files
            .as_ref()
            .map_or(Ok(()), |files| files.write(&self.own, SaveSlot::Player))
    }
}

#[cfg(test)]
mod tests {
    use capsule_screen::saved::SavedData;
    use rhai::{Dynamic, INT};

    use super::*;
    use crate::settings::UserFolder;

    fn number(saved: &SavedData, name: &str) -> Option<INT> {
        saved.get(name).and_then(|part| part.as_int().ok())
    }

    fn saved(parts: &[(&str, INT)]) -> SavedSlots {
        let saved = SavedData::default();
        for (name, part) in parts {
            saved.set((*name).to_owned(), Dynamic::from(*part));
        }
        saved.into()
    }

    #[test]
    fn only_the_shared_parts_come_back() {
        let folder = std::env::temp_dir().join(format!("capsule_keeper_{}", std::process::id()));
        let user = UserFolder::new(Some(folder.clone())).expect("a folder");
        let own = saved(&[("campaign", 1), ("options", 1)]);
        let keeper = SaveKeeper::new(own.clone(), Some(user.saves()), vec!["campaign".to_owned()]);
        let kept = keeper.keep(&saved(&[("campaign", 2), ("options", 2)]));
        let read = user.saves().read(SaveNumber::FIRST);
        std::fs::remove_dir_all(folder).expect("a folder");
        kept.expect("a file");
        for saved in [own, read.expect("a save")] {
            let saved = saved.player.chosen();
            assert_eq!(number(&saved, "campaign"), Some(2));
            assert_eq!(number(&saved, "options"), Some(1));
        }
    }

    #[test]
    fn another_save_is_not_the_one_of_the_player() {
        let own = saved(&[("campaign", 1)]);
        let keeper = SaveKeeper::new(own.clone(), None, vec!["campaign".to_owned()]);
        let shared = saved(&[("campaign", 2)]);
        shared.player.choose(SaveNumber::try_from(2).expect("a number"));
        shared
            .player
            .chosen()
            .set("campaign".to_owned(), Dynamic::from(3_i64));
        keeper.keep(&shared).expect("nothing to write");
        assert_eq!(number(&own.player.chosen(), "campaign"), Some(1));
    }
}
