use std::env::consts;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// Most characters of a name.
const LONGEST: usize = 32;

/// The kind of computer that a release is for, such as `windows-x86_64`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PlatformName(String);

/// A text is not the name of a kind of computer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{text}` is not the name of a platform, such as `windows-x86_64`")]
pub struct PlatformNameError {
    /// The text.
    pub text: String,
}

impl PlatformName {
    /// The one this program is made for.
    #[must_use]
    pub fn own() -> Self {
        Self(format!("{}-{}", consts::OS, consts::ARCH))
    }
}

impl FromStr for PlatformName {
    type Err = PlatformNameError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.to_owned().try_into()
    }
}

impl TryFrom<String> for PlatformName {
    type Error = PlatformNameError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let is_known =
            |letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit() || "-_".contains(letter);
        if text.is_empty() || text.len() > LONGEST || !text.chars().all(is_known) {
            return Err(PlatformNameError { text });
        }
        Ok(Self(text))
    }
}

impl From<PlatformName> for String {
    fn from(name: PlatformName) -> Self {
        name.0
    }
}

impl fmt::Display for PlatformName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_platform_can_name_a_file() {
        let own = PlatformName::own();
        assert_eq!(own.to_string().parse(), Ok(own));
        for text in ["", "../windows", "Windows", "a b", &"a".repeat(LONGEST + 1)] {
            assert!(text.parse::<PlatformName>().is_err(), "{text}");
        }
    }
}
