use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Seconds between two looks at the files.
const PERIOD: f64 = 1.0;

/// Notices the files that another program changes.
#[derive(Debug, Clone, Default)]
pub struct FileWatch {
    /// When each file had changed last.
    known: BTreeMap<PathBuf, SystemTime>,
    /// Moment of the next look, in seconds.
    next: f64,
}

impl FileWatch {
    /// The files that have changed since the last look, which a file seen for the first time has not.
    pub fn changed<'a>(
        &mut self,
        moment: f64,
        files: impl IntoIterator<Item = &'a PathBuf>,
    ) -> Vec<&'a PathBuf> {
        if moment < self.next {
            return Vec::new();
        }
        self.next = moment + PERIOD;
        let changed = files.into_iter().filter(|file| {
            let Some(last) = last_change(file) else {
                return false;
            };
            let before = self.known.insert((*file).clone(), last);
            before.is_some_and(|before| before != last)
        });
        changed.collect()
    }
}

/// When a file has changed last, or nothing when it is not there.
fn last_change(file: &Path) -> Option<SystemTime> {
    fs::metadata(file).ok()?.modified().ok()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_file_is_only_told_when_it_changes() {
        let path = std::env::temp_dir().join(format!("capsule_file_watch_{}", std::process::id()));
        fs::write(&path, "before").expect("a file");
        let mut watch = FileWatch::default();
        let files = [path.clone(), PathBuf::from("missing.png")];
        assert!(watch.changed(0.0, &files).is_empty());
        let file = fs::File::options().write(true).open(&path).expect("a file");
        let later = SystemTime::now() + Duration::from_secs(5);
        file.set_modified(later).expect("a file that can be changed");
        assert!(watch.changed(0.5, &files).is_empty());
        assert_eq!(watch.changed(1.0, &files), [&path]);
        assert!(watch.changed(2.0, &files).is_empty());
        fs::remove_file(&path).expect("a file that can be removed");
    }
}
