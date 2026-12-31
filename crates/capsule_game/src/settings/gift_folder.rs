use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use capsule_network::service::{PrizeDigest, PrizeFiles};
use tracing::warn;

use super::SettingsError;
use super::text_file::write_file;

/// Extension of the files of a mod as the server sends them.
const EXTENSION: &str = "gift";

/// The mods that the server gives to everybody, kept as they came to be there before it answers and while it is away.
///
/// The name of each file is what sums it up, so that one that somebody has changed is not used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiftFolder(PathBuf);

impl GiftFolder {
    /// The given folder.
    pub(super) const fn new(path: PathBuf) -> Self {
        Self(path)
    }

    /// The mods that are there as they came, those that cannot be used being left out.
    pub fn read(&self) -> Vec<(PrizeDigest, PrizeFiles)> {
        let mut gifts = Vec::new();
        for path in self.files() {
            match read_gift(&path) {
                Ok(Some(gift)) => gifts.push(gift),
                Ok(None) => warn!(path = %path.display(), "a mod of the server is damaged"),
                Err(error) => warn!(
                    "a mod of the server is not read: {:#}",
                    anyhow::Error::from(error)
                ),
            }
        }
        gifts
    }

    /// Keeps a mod.
    ///
    /// # Errors
    /// Fails when the file cannot be written.
    pub fn keep(&self, digest: &PrizeDigest, packed: &[u8]) -> Result<(), SettingsError> {
        write_file(&self.file(digest), packed)
    }

    /// Forgets every mod but some.
    pub fn retain(&self, kept: &BTreeSet<PrizeDigest>) {
        let kept: BTreeSet<_> = kept.iter().map(|digest| self.file(digest)).collect();
        for path in self.files().iter().filter(|path| !kept.contains(*path)) {
            if let Err(error) = fs::remove_file(path) {
                warn!(path = %path.display(), "a mod of the server is not removed: {error}");
            }
        }
    }

    fn file(&self, digest: &PrizeDigest) -> PathBuf {
        self.0.join(digest.to_string()).with_extension(EXTENSION)
    }

    /// Every file that may be a mod.
    fn files(&self) -> Vec<PathBuf> {
        let entries = match fs::read_dir(&self.0) {
            Ok(entries) => entries,
            Err(error) => {
                if error.kind() != io::ErrorKind::NotFound {
                    warn!("the mods of the server are not read: {error}");
                }
                return Vec::new();
            }
        };
        let paths = entries.flatten().map(|entry| entry.path());
        paths
            .filter(|path| path.extension() == Some(OsStr::new(EXTENSION)))
            .collect()
    }
}

/// Reads the files of a mod, or nothing when they are not those that came.
fn read_gift(path: &Path) -> Result<Option<(PrizeDigest, PrizeFiles)>, SettingsError> {
    let packed = fs::read(path).map_err(|source| SettingsError::Unreadable {
        path: path.to_owned(),
        source,
    })?;
    let digest = PrizeDigest::of(&packed);
    if path.file_stem() != Some(OsStr::new(&digest.to_string())) {
        return Ok(None);
    }
    Ok(PrizeFiles::unpack(&packed).ok().map(|files| (digest, files)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mod_of_the_server_is_kept_until_it_gives_others() {
        let path = std::env::temp_dir().join(format!("capsule_gifts_{}", std::process::id()));
        let folder = GiftFolder::new(path.clone());
        assert!(folder.read().is_empty());
        let gift = |name: &str| {
            let files = PrizeFiles([(name.to_owned(), b"some text".to_vec())].into());
            let packed = files.pack().expect("few files");
            (PrizeDigest::of(&packed), files, packed)
        };
        let (star, comet) = (gift("star"), gift("comet"));
        for (digest, _, packed) in [&star, &comet] {
            folder.keep(digest, packed).expect("a written file");
        }
        assert_eq!(folder.read().len(), 2);
        folder.retain(&[star.0].into());
        assert_eq!(folder.read(), [(star.0, star.1)]);
        // Nobody plays with one that has been changed.
        fs::write(folder.file(&star.0), comet.2).expect("a written file");
        assert!(folder.read().is_empty());
        fs::remove_dir_all(path).expect("the folder of the test");
    }
}
