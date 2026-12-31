use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use capsule_update::download::UpdateSource;
use capsule_update::link::{UpdateLink, UpdateNews};
use capsule_update::placing::GameFolder;

use super::release_house::files;

/// Longest time that anything takes.
const PATIENCE: Duration = Duration::from_secs(30);
/// Time between two looks.
const REST: Duration = Duration::from_millis(2);

/// The game of somebody who plays.
pub struct TestedCopy {
    pub game: GameFolder,
    pub folder: PathBuf,
}

impl TestedCopy {
    /// Looks for the next release.
    pub fn look(&self, source: UpdateSource) -> UpdateLink {
        UpdateLink::open(self.game.clone(), source).expect("a thread")
    }

    /// What the files of the game are, but for the folder of the next release.
    pub fn content(&self) -> BTreeMap<String, Vec<u8>> {
        content(&self.folder)
    }
}

/// What the files of a game are, but for the folder of the next release.
pub fn content(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let known = files(folder).into_iter().map(|path| {
        let name = path.strip_prefix(folder).expect("a file of the game");
        let name = name.to_str().expect("a name").replace('\\', "/");
        (name, fs::read(&path).expect("a file"))
    });
    known.filter(|(name, _)| !name.starts_with("update/")).collect()
}

/// Waits until something is told of the next release.
#[track_caller]
pub fn learn<T>(link: &UpdateLink, mut look: impl FnMut(&UpdateNews) -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        let news = link.news();
        if let Some(found) = news.as_ref().and_then(&mut look) {
            return found;
        }
        assert!(start.elapsed() < PATIENCE, "nothing but {news:?}");
        sleep(REST);
    }
}
