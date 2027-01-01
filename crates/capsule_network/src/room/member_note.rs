use std::fmt;
use std::str::FromStr;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

/// What a player shows the others of their party or room, which only the game reads.
///
/// An empty one shows nothing, and every copy is the same text in memory.
#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct MemberNote(Arc<str>);

/// A text cannot be shown to the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a note has {length} bytes, and at most {} are allowed", MemberNote::LONGEST)]
pub struct MemberNoteError {
    /// Its number of bytes.
    pub length: usize,
}

impl MemberNote {
    /// Most bytes of a note.
    pub const LONGEST: usize = 4 * 1024;

    /// The note.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether it shows nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl TryFrom<String> for MemberNote {
    type Error = MemberNoteError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        if text.len() > Self::LONGEST {
            return Err(MemberNoteError { length: text.len() });
        }
        Ok(Self(text.into()))
    }
}

impl FromStr for MemberNote {
    type Err = MemberNoteError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.to_owned().try_into()
    }
}

impl From<MemberNote> for String {
    fn from(note: MemberNote) -> Self {
        note.as_str().to_owned()
    }
}

impl fmt::Debug for MemberNote {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "MemberNote({} bytes)", self.0.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_short() {
        let longest = "a".repeat(MemberNote::LONGEST);
        assert_eq!(longest.parse::<MemberNote>().expect("a note").as_str(), longest);
        let error = MemberNoteError {
            length: MemberNote::LONGEST + 1,
        };
        assert_eq!(format!("{longest}a").parse::<MemberNote>(), Err(error));
        assert!(MemberNote::default().is_empty());
    }

    #[test]
    fn a_note_that_is_too_long_is_not_read() {
        let written = |length: usize| postcard::to_allocvec(&"a".repeat(length)).expect("some bytes");
        let read = |bytes: &[u8]| postcard::from_bytes::<MemberNote>(bytes).is_ok();
        assert!(read(&written(MemberNote::LONGEST)));
        assert!(!read(&written(MemberNote::LONGEST + 1)));
    }
}
