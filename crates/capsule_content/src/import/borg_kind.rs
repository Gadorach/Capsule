use std::fmt;

use serde::Deserialize;
use thiserror::Error;

const PREFIX: &str = "pl";
const HEXADECIMAL: u32 = 16;
/// Digits of the family, and of the variant.
const PART_LENGTH: usize = 2;

/// A borg, by its place in the tables of the disc.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(try_from = "String")]
pub struct BorgKind {
    /// Its family.
    pub family: u32,
    /// Its place in the family.
    pub variant: u32,
}

/// The text does not name a borg of the disc.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{text}` is not a borg of the disc, such as `pl0600`")]
pub struct InvalidBorgKind {
    /// The rejected text.
    pub text: String,
}

impl BorgKind {
    /// The number the game gives it.
    pub(super) const fn number(self) -> u32 {
        (self.family << u8::BITS) | self.variant
    }

    /// The borg the game gives a number.
    pub(super) const fn from_number(number: u16) -> Self {
        let [family, variant] = number.to_be_bytes();
        Self {
            family: family as u32,
            variant: variant as u32,
        }
    }

    /// The borg after it in its family.
    pub(super) const fn next(self) -> Self {
        Self {
            family: self.family,
            variant: self.variant + 1,
        }
    }
}

impl TryFrom<String> for BorgKind {
    type Error = InvalidBorgKind;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let parts = text.strip_prefix(PREFIX);
        let parts = parts.and_then(|digits| digits.split_at_checked(PART_LENGTH));
        let numbers = parts.and_then(|(family, variant)| {
            let number = |part| u8::from_str_radix(part, HEXADECIMAL).ok();
            Some((number(family)?, number(variant)?))
        });
        match numbers {
            Some((family, variant)) if text.len() == PREFIX.len() + PART_LENGTH * 2 => Ok(Self {
                family: family.into(),
                variant: variant.into(),
            }),
            _ => Err(InvalidBorgKind { text }),
        }
    }
}

impl fmt::Display for BorgKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{PREFIX}{:02x}{:02x}", self.family, self.variant)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_borg_keeps_its_name() {
        let kind = BorgKind::try_from("pl061b".to_owned()).expect("a borg of the disc");
        assert_eq!((kind.family, kind.variant), (0x06, 0x1b));
        assert_eq!(kind.number(), 0x61b);
        assert_eq!(BorgKind::from_number(0x61b), kind);
        assert_eq!(kind.to_string(), "pl061b");
        for text in ["pl06", "pl061b0", "061b", "pl06zz", "plé1b"] {
            assert!(BorgKind::try_from(text.to_owned()).is_err(), "{text}");
        }
    }
}
