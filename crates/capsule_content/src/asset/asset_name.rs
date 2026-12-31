use std::fmt;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// End of the names of the files the disc keeps compressed.
const COMPRESSED_EXTENSION: &str = "arz";
/// What parts the folders of a name.
const SEPARATOR: char = '/';

/// A file name, relative to the disc or to the assets of a mod.
///
/// It never leaves the folder it is relative to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct AssetName(String);

/// The text cannot name an asset.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{text}` is not an asset name: it must be a relative path without `..`")]
pub struct InvalidAssetName {
    /// The rejected text.
    pub text: String,
}

impl AssetName {
    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name of a file that this one refers to, by a path relative to its folder.
    ///
    /// # Errors
    /// Fails when the path leaves the folder both files are relative to.
    pub fn neighbour(&self, path: &str) -> Result<Self, InvalidAssetName> {
        let mut segments: Vec<_> = self.0.split(SEPARATOR).collect();
        segments.pop();
        for segment in path.split(SEPARATOR) {
            match segment {
                "." => {}
                ".." if segments.pop().is_some() => {}
                _ => segments.push(segment),
            }
        }
        Self::try_from(segments.join(&SEPARATOR.to_string()))
    }

    /// Whether the whole file is compressed.
    #[must_use]
    pub fn is_compressed(&self) -> bool {
        let extension = Path::new(&self.0).extension();
        extension.is_some_and(|extension| extension.eq_ignore_ascii_case(COMPRESSED_EXTENSION))
    }
}

impl TryFrom<String> for AssetName {
    type Error = InvalidAssetName;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let stays_inside = Path::new(&text)
            .components()
            .all(|component| matches!(component, Component::Normal(_)));
        if text.is_empty() || !stays_inside || text.contains(['\\', ':']) {
            return Err(InvalidAssetName { text });
        }
        Ok(Self(text))
    }
}

impl From<AssetName> for String {
    fn from(name: AssetName) -> Self {
        name.0
    }
}

impl fmt::Display for AssetName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_end_of_a_name_tells_whether_the_file_is_compressed() {
        let is_compressed = |text: &str| AssetName::try_from(text.to_owned()).unwrap().is_compressed();
        assert!(is_compressed("titles.arz"));
        assert!(!is_compressed("titles.arc"));
        assert!(!is_compressed("arz"));
    }

    #[test]
    fn a_name_is_relative_to_the_folder_of_the_file_that_gives_it() {
        let name = AssetName::try_from("models/ninja/body.fbx".to_owned()).unwrap();
        let found = |path: &str| name.neighbour(path).map(String::from);
        assert_eq!(found("skin.png").as_deref(), Ok("models/ninja/skin.png"));
        assert_eq!(found("./../wood/oak.png").as_deref(), Ok("models/wood/oak.png"));
        assert_eq!(found("../../oak.png").as_deref(), Ok("oak.png"));
        assert!(found("../../../oak.png").is_err());
        assert!(found("C:/oak.png").is_err());
    }

    #[test]
    fn names_stay_in_their_folder() {
        assert!(AssetName::try_from("models/ninja.arc".to_owned()).is_ok());
        for text in [
            "",
            "../secret",
            "/etc/passwd",
            "C:/secret",
            "a\\..\\b",
            "a/../../b",
        ] {
            assert!(AssetName::try_from(text.to_owned()).is_err(), "{text}");
        }
    }
}
