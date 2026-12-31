use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// What tells a tournament from the others that a server knows.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TournamentName(String);

/// A text cannot name a tournament.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "a tournament is named with 1 to {} small letters, digits or `_`",
    TournamentName::LONGEST
)]
pub struct TournamentNameError;

impl TournamentName {
    /// Most characters of a name.
    pub const LONGEST: usize = 64;

    /// The name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for TournamentName {
    type Err = TournamentNameError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.to_owned().try_into()
    }
}

impl TryFrom<String> for TournamentName {
    type Error = TournamentNameError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let is_right = |letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '_';
        if text.is_empty() || text.len() > Self::LONGEST || !text.chars().all(is_right) {
            return Err(TournamentNameError);
        }
        Ok(Self(text))
    }
}

impl From<TournamentName> for String {
    fn from(name: TournamentName) -> Self {
        name.0
    }
}

impl fmt::Display for TournamentName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tournament_has_a_plain_name() {
        let name: TournamentName = "saturday_8".parse().expect("a name");
        assert_eq!(name.to_string(), "saturday_8");
        let longest = "a".repeat(TournamentName::LONGEST + 1);
        for wrong in ["", "Saturday", "a b", "été", &longest] {
            assert_eq!(
                wrong.parse::<TournamentName>(),
                Err(TournamentNameError),
                "{wrong}"
            );
        }
    }
}
