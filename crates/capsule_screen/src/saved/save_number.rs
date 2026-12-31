use std::fmt;
use std::num::{NonZeroU32, ParseIntError, TryFromIntError};
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// Which of the saves of the player it is, counted from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SaveNumber(NonZeroU32);

impl SaveNumber {
    /// The one a player starts with.
    pub const FIRST: Self = Self(NonZeroU32::MIN);
}

impl Default for SaveNumber {
    fn default() -> Self {
        Self::FIRST
    }
}

impl fmt::Display for SaveNumber {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl FromStr for SaveNumber {
    type Err = ParseIntError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.parse().map(Self)
    }
}

impl TryFrom<i64> for SaveNumber {
    type Error = TryFromIntError;

    fn try_from(number: i64) -> Result<Self, Self::Error> {
        NonZeroU32::try_from(u32::try_from(number)?).map(Self)
    }
}

impl From<SaveNumber> for i64 {
    fn from(number: SaveNumber) -> Self {
        Self::from(number.0.get())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_counted_from_1() {
        assert_eq!("1".parse(), Ok(SaveNumber::FIRST));
        assert_eq!(SaveNumber::try_from(1), Ok(SaveNumber::default()));
        assert_eq!(i64::from(SaveNumber::FIRST), 1);
        assert!("0".parse::<SaveNumber>().is_err());
        assert!(SaveNumber::try_from(-1).is_err());
    }
}
