use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use walkdir::{DirEntry, WalkDir};

use super::release_list::is_releasable;
use super::whole_file::write_whole;
use super::{
    FileDigest, PlatformName, Release, ReleaseFolderError, ReleasePlan, ReleasedFile, VERSION_FILE, pack,
};

/// What the name of the list of a release ends with.
const LIST_EXTENSION: &str = "toml";
/// Folder of the packed files, whose names are the digests of what they are once unpacked.
const FILES_FOLDER: &str = "files";

/// The folder from which a server gives the releases.
///
/// The names of its files are never used twice for something else.
/// So the folder of a newer release can be added to an older one, in any order and without replacing anything.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReleaseFolder(PathBuf);

impl ReleaseFolder {
    /// Uses a folder, which does not have to be there.
    #[must_use]
    pub const fn new(path: PathBuf) -> Self {
        Self(path)
    }

    /// The last release for each kind of computer.
    ///
    /// # Errors
    /// Fails when a list cannot be read or is not valid.
    pub fn last(&self) -> Result<BTreeMap<PlatformName, Release>, ReleaseFolderError> {
        let mut last: BTreeMap<_, Release> = BTreeMap::new();
        for (_, release) in self.lists()? {
            let known = last.get(&release.platform);
            if known.is_none_or(|known| known.number < release.number) {
                last.insert(release.platform.clone(), release);
            }
        }
        Ok(last)
    }

    /// Where the packed bytes of a file are.
    #[must_use]
    pub fn packed(&self, digest: &FileDigest) -> PathBuf {
        self.0.join(FILES_FOLDER).join(digest.to_string())
    }

    /// Makes a release from a game that can be played, which is told that it is this release.
    ///
    /// # Errors
    /// Fails when a file cannot be read or written, or when the release is not after the last one.
    pub fn add(&self, plan: &ReleasePlan<'_>) -> Result<Release, ReleaseFolderError> {
        let last = self.last()?;
        if let Some(last) = last.get(&plan.platform).filter(|last| last.number >= plan.number) {
            return Err(ReleaseFolderError::NotNewer {
                number: plan.number,
                last: last.number,
            });
        }
        let release = Release {
            number: plan.number,
            platform: plan.platform.clone(),
            program: plan.program.clone(),
            files: self.pack_all(plan.game)?,
        };
        let list = release.written().map_err(|source| ReleaseFolderError::Release {
            path: plan.game.to_owned(),
            source,
        })?;
        let name = format!("{}-{}.{LIST_EXTENSION}", release.number, release.platform);
        for path in [self.0.join(name), plan.game.join(VERSION_FILE)] {
            write_whole(&path, list.as_bytes()).map_err(|source| unwritable(&path, source))?;
        }
        Ok(release)
    }

    /// Removes the releases that are not the last ones, and the files that none of the others has.
    ///
    /// # Errors
    /// Fails when a file cannot be read or removed.
    pub fn tidy(&self) -> Result<(), ReleaseFolderError> {
        let last = self.last()?;
        for (path, release) in self.lists()? {
            if last[&release.platform].number != release.number {
                remove(&path)?;
            }
        }
        let files = last.values().flat_map(|release| release.files.values());
        let used: BTreeSet<_> = files.map(|file| file.digest.to_string()).collect();
        for entry in entries(&self.0.join(FILES_FOLDER))? {
            let is_used = entry.file_name().to_str().is_some_and(|name| used.contains(name));
            if entry.file_type().is_file() && !is_used {
                remove(entry.path())?;
            }
        }
        Ok(())
    }

    /// Every release that is there, by the file that lists it.
    fn lists(&self) -> Result<Vec<(PathBuf, Release)>, ReleaseFolderError> {
        let mut lists = Vec::new();
        for entry in entries(&self.0)? {
            let path = entry.into_path();
            if path.extension() != Some(OsStr::new(LIST_EXTENSION)) {
                continue;
            }
            let text = fs::read_to_string(&path).map_err(|source| unreadable(&path, source))?;
            let release = Release::read(&text).map_err(|source| ReleaseFolderError::Release {
                path: path.clone(),
                source,
            })?;
            lists.push((path, release));
        }
        Ok(lists)
    }

    /// Packs the files of a game, but for those that are already there.
    fn pack_all(&self, game: &Path) -> Result<BTreeMap<String, ReleasedFile>, ReleaseFolderError> {
        let mut files = BTreeMap::new();
        for entry in WalkDir::new(game).sort_by_file_name() {
            let entry = entry.map_err(|source| unlisted(game, source))?;
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            let name = name_in(game, path)?;
            if is_releasable(&name) {
                files.insert(name, self.pack_file(path)?);
            }
        }
        Ok(files)
    }

    fn pack_file(&self, path: &Path) -> Result<ReleasedFile, ReleaseFolderError> {
        let bytes = fs::read(path).map_err(|source| unreadable(path, source))?;
        let digest = FileDigest::of(&bytes);
        let place = self.packed(&digest);
        let packed = match fs::metadata(&place) {
            Ok(known) => known.len(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let packed = pack(&bytes);
                write_whole(&place, &packed).map_err(|source| unwritable(&place, source))?;
                packed.len() as u64
            }
            Err(source) => return Err(unreadable(&place, source)),
        };
        Ok(ReleasedFile {
            size: bytes.len() as u64,
            packed,
            digest,
        })
    }
}

/// What a folder has, which is nothing when it is not there.
fn entries(folder: &Path) -> Result<Vec<DirEntry>, ReleaseFolderError> {
    if !folder.exists() {
        return Ok(Vec::new());
    }
    let entries = WalkDir::new(folder).min_depth(1).max_depth(1).sort_by_file_name();
    let entries = entries.into_iter().collect::<Result<_, _>>();
    entries.map_err(|source| unlisted(folder, source))
}

/// The path of a file from the folder of the game, as a release writes it.
fn name_in(game: &Path, path: &Path) -> Result<String, ReleaseFolderError> {
    let inside = path.strip_prefix(game).unwrap_or(path);
    let parts: Option<Vec<_>> = inside.iter().map(OsStr::to_str).collect();
    let parts = parts.ok_or_else(|| ReleaseFolderError::Name {
        path: path.to_owned(),
    })?;
    Ok(parts.join("/"))
}

fn remove(path: &Path) -> Result<(), ReleaseFolderError> {
    fs::remove_file(path).map_err(|source| ReleaseFolderError::Unremovable {
        path: path.to_owned(),
        source,
    })
}

fn unlisted(folder: &Path, source: walkdir::Error) -> ReleaseFolderError {
    ReleaseFolderError::Folder {
        path: folder.to_owned(),
        source,
    }
}

fn unreadable(path: &Path, source: io::Error) -> ReleaseFolderError {
    ReleaseFolderError::Unreadable {
        path: path.to_owned(),
        source,
    }
}

fn unwritable(path: &Path, source: io::Error) -> ReleaseFolderError {
    ReleaseFolderError::Unwritable {
        path: path.to_owned(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use std::{env, process};

    use super::super::unpack;
    use super::*;

    fn write(game: &Path, files: &[(&str, &str)]) {
        for (path, text) in files {
            write_whole(&game.join(path), text.as_bytes()).expect("a file");
        }
    }

    fn plan<'a>(game: &'a Path, number: &str) -> ReleasePlan<'a> {
        ReleasePlan {
            game,
            number: number.parse().expect("a number"),
            platform: "windows-x86_64".parse().expect("a platform"),
            program: "capsule.exe".to_owned(),
        }
    }

    #[test]
    fn a_folder_gives_the_last_release_and_keeps_only_its_files() {
        let folder = env::temp_dir().join(format!("capsule_releases_{}", process::id()));
        let game = folder.join("game");
        let releases = ReleaseFolder::new(folder.join("updates"));
        assert!(releases.last().expect("nothing").is_empty());
        write(
            &game,
            &[
                ("content/a.toml", "one"),
                ("mods/b/mod.toml", "two"),
                ("update/files/c", "three"),
            ],
        );
        let first = releases.add(&plan(&game, "2026.12.30.1"));
        assert!(matches!(first, Err(ReleaseFolderError::Release { .. })));

        write(&game, &[("capsule.exe", "program")]);
        let first = releases.add(&plan(&game, "2026.12.30.1")).expect("a release");
        assert_eq!(
            first.files.keys().collect::<Vec<_>>(),
            ["capsule.exe", "content/a.toml", "mods/b/mod.toml"]
        );
        let own = fs::read_to_string(game.join(VERSION_FILE)).expect("the release of the game");
        assert_eq!(Release::read(&own).expect("a list"), first);
        let program = first.files["capsule.exe"];
        let packed = fs::read(releases.packed(&program.digest)).expect("a packed file");
        assert_eq!(packed.len() as u64, program.packed);
        assert_eq!(
            unpack(&packed, program.size).as_deref(),
            Ok(b"program".as_slice())
        );

        write(&game, &[("content/a.toml", "changed")]);
        let same = releases.add(&plan(&game, "2026.12.30.1"));
        assert!(matches!(same, Err(ReleaseFolderError::NotNewer { .. })));
        let second = releases.add(&plan(&game, "2026.12.30.2")).expect("a release");
        assert_eq!(releases.last().expect("a release")[&second.platform], second);
        let former = releases.packed(&first.files["content/a.toml"].digest);
        assert!(former.exists());
        releases.tidy().expect("a folder that can be written");
        assert!(!former.exists());
        assert!(releases.packed(&program.digest).exists());
        assert_eq!(releases.lists().expect("a release").len(), 1);
        fs::remove_dir_all(folder).expect("the folder of the test");
    }
}
