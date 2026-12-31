use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// What stands between the parts of a number.
const SEPARATOR: char = '.';
const MOST_MONTHS: u8 = 12;
const MOST_DAYS: u8 = 31;

/// The number of a release, which is the day it is made and its place among those of this day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct VersionNumber {
    // The order of the fields is the one of the releases.
    year: u16,
    month: u8,
    day: u8,
    place: u16,
}

/// A text is not the number of a release.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{text}` is not the number of a release, such as `2026.12.30.2`")]
pub struct VersionNumberError {
    /// The text.
    pub text: String,
}

impl VersionNumber {
    /// What the player reads of it, the year being left out.
    #[must_use]
    pub fn short(&self) -> String {
        format!("{}.{}.{}", self.day, self.month, self.place)
    }

    fn read(text: &str) -> Option<Self> {
        let mut parts = text.split(SEPARATOR);
        let number = Self {
            year: parts.next()?.parse().ok()?,
            month: parts.next()?.parse().ok()?,
            day: parts.next()?.parse().ok()?,
            place: parts.next()?.parse().ok()?,
        };
        let is_right = parts.next().is_none()
            && (1..=MOST_MONTHS).contains(&number.month)
            && (1..=MOST_DAYS).contains(&number.day);
        is_right.then_some(number)
    }
}

impl FromStr for VersionNumber {
    type Err = VersionNumberError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::read(text).ok_or_else(|| VersionNumberError {
            text: text.to_owned(),
        })
    }
}

impl TryFrom<String> for VersionNumber {
    type Error = VersionNumberError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<VersionNumber> for String {
    fn from(number: VersionNumber) -> Self {
        number.to_string()
    }
}

impl fmt::Display for VersionNumber {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}.{}.{}.{}",
            self.year, self.month, self.day, self.place
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(text: &str) -> VersionNumber {
        text.parse().expect("a number")
    }

    #[test]
    fn a_later_release_has_a_greater_number() {
        let ordered = [
            "2026.9.30.12",
            "2026.12.4.9",
            "2026.12.30.2",
            "2026.12.30.10",
            "2027.1.1.1",
        ];
        let numbers = ordered.map(number);
        assert!(numbers.is_sorted());
        assert_eq!(numbers.map(|number| number.to_string()), ordered);
        assert_eq!(number("2026.12.30.2").short(), "30.12.2");
    }

    #[test]
    fn a_number_has_a_day_and_a_place() {
        for text in [
            "",
            "2026.12.30",
            "2026.12.30.2.1",
            "2026.13.1.1",
            "2026.12.0.1",
            "a.1.1.1",
            "2026.1.1.-1",
        ] {
            assert!(text.parse::<VersionNumber>().is_err(), "{text}");
        }
    }
}
