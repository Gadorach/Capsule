use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// A short text that tells one thing from another, such as an identifier or a version.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Label(String);

/// A text cannot be a label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LabelError {
    /// It is too long.
    #[error("a label has {length} bytes, and at most {} are allowed", Label::LONGEST)]
    TooLong {
        /// Its number of bytes.
        length: usize,
    },
    /// It has something else than the letters, the digits and the signs of the alphabet of computers.
    #[error("a label has a character that is not allowed")]
    Character,
}

impl Label {
    /// Most bytes of a label.
    pub const LONGEST: usize = 64;

    /// The label.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for Label {
    type Err = LabelError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if text.len() > Self::LONGEST {
            return Err(LabelError::TooLong { length: text.len() });
        }
        if !text.chars().all(|letter| letter.is_ascii_graphic()) {
            return Err(LabelError::Character);
        }
        Ok(Self(text.to_owned()))
    }
}

impl TryFrom<String> for Label {
    type Error = LabelError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<Label> for String {
    fn from(label: Label) -> Self {
        label.0
    }
}

impl fmt::Display for Label {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_is_short_and_plain() {
        assert_eq!("0.1.0".parse::<Label>().expect("a label").as_str(), "0.1.0");
        assert_eq!("two words".parse::<Label>(), Err(LabelError::Character));
        assert_eq!(
            "a".repeat(65).parse::<Label>(),
            Err(LabelError::TooLong { length: 65 })
        );
    }
}
