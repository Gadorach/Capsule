use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Name of a definition, which is also the name of its file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DefinitionId(String);

/// The text cannot name a definition.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{text}` is not an identifier: use lowercase letters, digits and `_`")]
pub struct InvalidDefinitionId {
    /// The rejected text.
    pub text: String,
}

impl DefinitionId {
    /// The identifier as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for DefinitionId {
    type Error = InvalidDefinitionId;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let is_allowed = |character: char| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_'
        };
        if text.is_empty() || !text.chars().all(is_allowed) {
            return Err(InvalidDefinitionId { text });
        }
        Ok(Self(text))
    }
}

impl FromStr for DefinitionId {
    type Err = InvalidDefinitionId;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.to_owned().try_into()
    }
}

impl From<DefinitionId> for String {
    fn from(id: DefinitionId) -> Self {
        id.0
    }
}

impl fmt::Display for DefinitionId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_are_valid_file_names_everywhere() {
        assert!("pl0000".parse::<DefinitionId>().is_ok());
        assert!("my_mod_ninja".parse::<DefinitionId>().is_ok());
        for text in ["", "Ninja", "a b", "../a", "é", "a.b"] {
            assert!(text.parse::<DefinitionId>().is_err(), "{text}");
        }
    }
}
