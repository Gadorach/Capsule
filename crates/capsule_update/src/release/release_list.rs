use std::collections::BTreeMap;

use capsule_network::service::is_inside;
use serde::{Deserialize, Serialize};

use super::{PlatformName, ReleaseError, ReleasedFile, UPDATE_FOLDER, VERSION_FILE, VersionNumber};

/// A release of the game and everything it is made of.
///
/// A field that a program does not know is left aside, so that the programs of today can still read the releases of later.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    /// Its number.
    pub number: VersionNumber,
    /// The kind of computer it is for.
    pub platform: PlatformName,
    /// The file that starts the game.
    pub program: String,
    /// Its files by their paths, from the folder of the game with `/` between their parts.
    pub files: BTreeMap<String, ReleasedFile>,
}

impl Release {
    /// The release that a text lists.
    ///
    /// # Errors
    /// Fails when the text is not such a list, or when a file cannot be one of a release.
    pub fn read(text: &str) -> Result<Self, ReleaseError> {
        let release: Self = toml::from_str(text)?;
        release.check()?;
        Ok(release)
    }

    /// The text that lists it.
    ///
    /// # Errors
    /// Fails when a file cannot be one of a release.
    pub fn written(&self) -> Result<String, ReleaseError> {
        self.check()?;
        Ok(toml::to_string(self)?)
    }

    fn check(&self) -> Result<(), ReleaseError> {
        if let Some(path) = self.files.keys().find(|path| !is_releasable(path)) {
            return Err(ReleaseError::Path { path: path.clone() });
        }
        if !self.files.contains_key(&self.program) {
            return Err(ReleaseError::NoProgram {
                program: self.program.clone(),
            });
        }
        match self.files.iter().find(|(_, file)| !file.is_bounded()) {
            Some((path, _)) => Err(ReleaseError::TooLarge { path: path.clone() }),
            None => Ok(()),
        }
    }
}

/// Whether a path is the one of a file that a release can have.
///
/// What tells the release itself and what waits to be placed are not among its files.
pub fn is_releasable(path: &str) -> bool {
    let first = path.split('/').next().unwrap_or_default();
    // Windows takes the names that only differ by their capitals as the same ones, and leaves out the dots at their ends.
    let is_kept = |name: &str| first.trim_end_matches(['.', ' ']).eq_ignore_ascii_case(name);
    is_inside(path) && !is_kept(UPDATE_FOLDER) && !is_kept(VERSION_FILE)
}

#[cfg(test)]
mod tests {
    use super::super::FileDigest;
    use super::*;

    fn release(paths: &[&str]) -> Release {
        let file = |path: &&str| {
            let file = ReleasedFile {
                size: 3,
                packed: 2,
                digest: FileDigest::of(path.as_bytes()),
            };
            ((*path).to_owned(), file)
        };
        Release {
            number: "2026.12.30.2".parse().expect("a number"),
            platform: "windows-x86_64".parse().expect("a platform"),
            program: "capsule.exe".to_owned(),
            files: paths.iter().map(file).collect(),
        }
    }

    #[test]
    fn a_release_is_read_as_it_is_written() {
        let own = release(&["capsule.exe", "content/definitions/a b.toml", "mods/été/mod.toml"]);
        let text = own.written().expect("a list");
        assert!(text.starts_with("number = \"2026.12.30.2\"\n"), "{text}");
        assert_eq!(Release::read(&text).expect("the same list"), own);
    }

    #[test]
    fn what_a_later_release_adds_does_not_stop_an_older_program() {
        let own = release(&["capsule.exe"]);
        let text = own.written().expect("a list");
        let later = format!("channel = \"all\"\n{text}executable = true\n\n[notes]\nfr = \"Voici\"\n");
        assert_eq!(Release::read(&later).expect("the list"), own);
    }

    #[test]
    fn no_file_leads_out_of_the_game_nor_to_what_waits() {
        for path in [
            "",
            "../capsule.exe",
            "/capsule.exe",
            "C:/Windows/a.dll",
            "content\\a.toml",
            "content/../../a.toml",
            "version.toml",
            "Version.TOML",
            "update/files/a",
            "Update./files/a",
        ] {
            let own = release(&["capsule.exe", path]);
            assert!(matches!(own.written(), Err(ReleaseError::Path { .. })), "{path}");
            let text = toml::to_string(&own).expect("a text");
            assert!(
                matches!(Release::read(&text), Err(ReleaseError::Path { .. })),
                "{path}"
            );
        }
        let mut own = release(&["capsule.exe"]);
        own.files.get_mut("capsule.exe").expect("the file").size = ReleasedFile::LONGEST + 1;
        assert!(matches!(own.written(), Err(ReleaseError::TooLarge { .. })));
        let own = release(&["content/a.toml"]);
        assert!(matches!(own.written(), Err(ReleaseError::NoProgram { .. })));
    }
}
