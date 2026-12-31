//! The files of the player, which the screens show, and the copies the player makes.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capsule_content::asset::AssetReference;

use super::MenuEditor;
use crate::editor::EditorError;
use crate::editor::picture_files::{copy_name, copy_stem, files_of, read_picture, write_picture};
use crate::screen::PictureName;

impl MenuEditor {
    /// Shows a picture again when another program changes its file.
    pub(super) fn follow_files(&mut self, moment: f64) {
        let files: BTreeSet<PathBuf> = self.draft.files.values().cloned().collect();
        let changed: Vec<_> = self.watch.changed(moment, &files).into_iter().cloned().collect();
        for path in changed {
            let names = self.draft.files.iter().filter(|(_, file)| **file == path);
            for name in names.map(|(name, _)| name.clone()).collect::<Vec<_>>() {
                let outcome = self.replace(name, &path);
                self.tell(outcome);
            }
        }
    }

    pub(super) fn replace(&mut self, name: PictureName, path: &Path) -> Result<(), EditorError> {
        let picture = read_picture(path, self.longest_side)?;
        self.draft.changes.pictures.set(name.clone(), Arc::new(picture));
        self.draft.files.insert(name, path.to_owned());
        Ok(())
    }

    /// Replaces the pictures of a file with those of a folder that have the names of their copies.
    pub(super) fn replace_all(&mut self, file: &AssetReference, folder: &Path) -> Result<(), EditorError> {
        let files = files_of(folder)?;
        for name in self.shelf.names(file) {
            let stem = copy_stem(&name);
            if let Some((_, path)) = files.iter().find(|(known, _)| *known == stem) {
                self.replace(name, path)?;
            }
        }
        Ok(())
    }

    pub(super) fn export(&mut self, name: &PictureName, path: &Path) -> Result<(), EditorError> {
        let picture = self.shelf.picture(name, &self.draft);
        picture.map_or(Ok(()), |picture| write_picture(path, &picture.shown))
    }

    pub(super) fn export_all(&mut self, file: &AssetReference, folder: &Path) -> Result<(), EditorError> {
        for name in self.shelf.names(file) {
            self.export(&name, &folder.join(copy_name(&name)))?;
        }
        Ok(())
    }
}
