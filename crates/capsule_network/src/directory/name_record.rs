use std::fmt;
use std::str::FromStr;

use crate::account::PublicKey;

/// What stands between the parts of a record.
const SEPARATOR: char = ' ';

/// Who has a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NameRecord {
    /// The player.
    pub key: PublicKey,
    /// What tells the computer the player uses from those they have used before, whose numbers are smaller.
    pub session: u64,
}

impl NameRecord {
    /// Longest step between two numbers.
    ///
    /// The steps are not all the same, so that two computers that come at once do not get the same number.
    const LONGEST_STEP: u64 = 1 << 16;

    /// The record of a player who comes, given the one that is there.
    pub fn next(key: PublicKey, former: Option<Self>) -> Self {
        let former = former.filter(|former| former.key == key);
        let session = former.map_or(0, |former| former.session);
        Self {
            key,
            session: session.saturating_add(fastrand::u64(1..=Self::LONGEST_STEP)),
        }
    }

    /// Whether the player has gone to another computer since this record.
    pub fn is_before(&self, other: &Self) -> bool {
        self.key == other.key && self.session < other.session
    }
}

/// A text is not a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a record is a key and a number")]
pub struct NameRecordError;

impl fmt::Display for NameRecord {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}{SEPARATOR}{}", self.key, self.session)
    }
}

impl FromStr for NameRecord {
    type Err = NameRecordError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (key, session) = text.split_once(SEPARATOR).ok_or(NameRecordError)?;
        Ok(Self {
            key: key.parse().map_err(|_| NameRecordError)?,
            session: session.parse().map_err(|_| NameRecordError)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_computer_has_the_highest_number() {
        let [own, other] = [3, 4].map(|byte| PublicKey::new([byte; PublicKey::BYTES]));
        let first = NameRecord::next(own, None);
        let second = NameRecord::next(own, Some(first));
        assert!(first.is_before(&second));
        assert!(!second.is_before(&first));
        assert!(!first.is_before(&NameRecord::next(other, Some(second))));
    }

    #[test]
    fn a_record_is_read_as_it_is_written() {
        let record = NameRecord {
            key: PublicKey::new([3; PublicKey::BYTES]),
            session: 12,
        };
        assert_eq!(record.to_string().parse(), Ok(record));
        for wrong in ["", "12", "0303 12", &format!("{} x", record.key)] {
            assert_eq!(wrong.parse::<NameRecord>(), Err(NameRecordError), "{wrong}");
        }
    }
}
