use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use super::UpdateFault;
use crate::placing::{GameFolder, UpdatePlan};
use crate::release::{FileDigest, Release, ReleasedFile, digest_of, unpack, write_whole};
use crate::wire::WantedFile;

/// A file that does not wait yet, what has been downloaded of it being kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeededFile {
    /// The file.
    pub file: ReleasedFile,
    /// Every path it has in the release.
    pub names: Vec<String>,
    /// The packed bytes that are already there.
    pub from: u64,
}

impl NeededFile {
    /// Those that a copy of the game needs to become another release.
    ///
    /// # Errors
    /// Fails when a file that waits cannot be read.
    pub fn find(game: &GameFolder, plan: &UpdatePlan, next: &Release) -> Result<Vec<Self>, UpdateFault> {
        let mut needed: BTreeMap<FileDigest, Self> = BTreeMap::new();
        for name in &plan.placed {
            let Some(file) = next.files.get(name) else {
                continue;
            };
            let waiting = game.waiting(name);
            if digest_of(&waiting).map_err(unkept(waiting))? == Some(file.digest) {
                continue;
            }
            let known = needed.entry(file.digest).or_insert_with(|| Self {
                file: *file,
                names: Vec::new(),
                from: 0,
            });
            known.names.push(name.clone());
        }
        for needed in needed.values_mut() {
            let part = game.part(&needed.file.digest);
            needed.from = match fs::metadata(&part) {
                Ok(part) => part.len(),
                Err(error) if error.kind() == io::ErrorKind::NotFound => 0,
                Err(error) => return Err(unkept(part)(error)),
            };
        }
        Ok(needed.into_values().collect())
    }

    /// What the server is asked.
    pub(super) const fn wanted(&self) -> WantedFile {
        WantedFile {
            digest: self.file.digest,
            from: self.from,
        }
    }

    /// The packed bytes that have still to come.
    #[must_use]
    pub const fn left(&self) -> u64 {
        self.file.packed.saturating_sub(self.from)
    }

    /// Where the bytes that come are kept, after those that are already there.
    pub(super) fn open(&self, game: &GameFolder) -> Result<File, UpdateFault> {
        let path = game.part(&self.file.digest);
        let folder = path.parent().map_or(Ok(()), fs::create_dir_all);
        let opened = folder.and_then(|()| OpenOptions::new().create(true).append(true).open(&path));
        opened.map_err(unkept(path))
    }

    /// Lets the file wait under all its paths once every byte is there, or forgets it when it is not the right one.
    pub(super) fn finish(&self, game: &GameFolder) -> Result<(), UpdateFault> {
        let part = game.part(&self.file.digest);
        let packed = fs::read(&part).map_err(unkept(part.clone()))?;
        let bytes = unpack(&packed, self.file.size).ok();
        let bytes = bytes.filter(|bytes| FileDigest::of(bytes) == self.file.digest);
        if let Some(bytes) = &bytes {
            for name in &self.names {
                let waiting = game.waiting(name);
                write_whole(&waiting, bytes).map_err(unkept(waiting))?;
            }
        }
        remove(&part)?;
        bytes.map(|_| ()).ok_or_else(|| UpdateFault::Damaged {
            name: self.names.join(", "),
        })
    }
}

fn remove(path: &Path) -> Result<(), UpdateFault> {
    fs::remove_file(path).map_err(unkept(path.to_owned()))
}

/// What is told of a file that cannot be kept.
pub(super) fn unkept(path: PathBuf) -> impl FnOnce(io::Error) -> UpdateFault {
    |source| UpdateFault::Unkept { path, source }
}
