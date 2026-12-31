use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::screen::{NewMusic, PictureName, ScreenChanges};

/// What the editor has changed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EditDraft {
    /// What the screens show and play.
    pub changes: ScreenChanges,
    /// Where the new pictures come from, those of the disc that are back at their place having no file.
    pub files: BTreeMap<PictureName, PathBuf>,
}

impl EditDraft {
    /// Whether it has files of the player that another one does not have.
    fn has_new_files(&self, before: &Self) -> bool {
        let mut pictures = self.changes.pictures.changes_since(&before.changes.pictures);
        let mut musics = self.changes.musics.changes_since(&before.changes.musics);
        pictures.any(|name| self.files.contains_key(name))
            || musics.any(|(_, music)| matches!(music, Some(NewMusic::File(_))))
    }

    /// Whether what another one does not have goes into a mod: files of the player, or what the screens have besides
    /// their scripts.
    pub fn needs_mod(&self, before: &Self) -> bool {
        let mut contents = self.changes.contents.changes_since(&before.changes.contents);
        contents.next().is_some() || self.has_new_files(before)
    }
}
