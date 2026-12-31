use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization as _;

/// The name of a player online, which is the one of an account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PlayerName(String);

/// A text cannot be the name of a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PlayerNameError {
    /// It is too short or too long.
    #[error(
        "the name of a player has {length} characters, and between {} and {} are allowed",
        PlayerName::SHORTEST,
        PlayerName::LONGEST
    )]
    Length {
        /// Its number of characters.
        length: usize,
    },
    /// It has something else than letters, digits and a few signs.
    #[error("the name of a player has a character that is not allowed")]
    Character,
}

impl PlayerName {
    /// Fewest characters of a name.
    pub const SHORTEST: usize = 3;
    /// Most characters of a name.
    pub const LONGEST: usize = 16;
    /// What a name can have besides letters and digits, never twice in a row.
    pub const SIGNS: &str = " -_.";

    /// The name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name as it is compared, two players never having the same one.
    #[must_use]
    pub fn folded(&self) -> String {
        self.0.nfkc().flat_map(char::to_lowercase).collect()
    }
}

impl FromStr for PlayerName {
    type Err = PlayerNameError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let text: String = text.trim().nfc().collect();
        let length = text.chars().count();
        if !(Self::SHORTEST..=Self::LONGEST).contains(&length) {
            return Err(PlayerNameError::Length { length });
        }
        let mut follows_sign = false;
        for letter in text.chars() {
            let is_sign = Self::SIGNS.contains(letter);
            if (is_sign && follows_sign) || !(is_sign || letter.is_alphanumeric()) {
                return Err(PlayerNameError::Character);
            }
            follows_sign = is_sign;
        }
        Ok(Self(text))
    }
}

impl TryFrom<String> for PlayerName {
    type Error = PlayerNameError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<PlayerName> for String {
    fn from(name: PlayerName) -> Self {
        name.0
    }
}

impl fmt::Display for PlayerName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(text: &str) -> Result<PlayerName, PlayerNameError> {
        text.parse()
    }

    #[test]
    fn a_name_is_short_and_can_be_read() {
        assert_eq!(name("  Élan 2 ").expect("a name").as_str(), "Élan 2");
        assert_eq!(name("ab "), Err(PlayerNameError::Length { length: 2 }));
        assert_eq!(name(&"é".repeat(17)), Err(PlayerNameError::Length { length: 17 }));
        assert!(name(&"é".repeat(16)).is_ok());
        assert!(name("カケル").is_ok());
        for wrong in ["a\u{7}bc", "a  b", "a-_b", "<abc>", "a\nb"] {
            assert_eq!(name(wrong), Err(PlayerNameError::Character), "{wrong:?}");
        }
    }

    #[test]
    fn two_names_that_look_the_same_are_the_same() {
        let folded = |text| name(text).expect("a name").folded();
        assert_eq!(folded("Élan"), folded("e\u{301}LAN"));
        assert_eq!(folded("Kou1"), folded("ＫＯＵ１"));
        assert_ne!(folded("Kou1"), folded("Kou2"));
    }
}
