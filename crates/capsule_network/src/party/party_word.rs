use std::fmt;
use std::str::FromStr;

#[cfg(feature = "transport")]
use iroh::SecretKey;
use serde::{Deserialize, Serialize};

use crate::account::digits;

/// What only those of a party know, and those they give it to.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartyWord([u8; Self::BYTES]);

/// A text cannot be the word of a party.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "the word of a party is written with the digits of {} bytes",
    PartyWord::BYTES
)]
pub struct PartyWordError;

impl PartyWord {
    /// Bytes of a word, too many for anybody to guess one.
    pub const BYTES: usize = 16;

    /// A word that nobody knows yet.
    #[cfg(feature = "transport")]
    #[must_use]
    pub fn draw() -> Self {
        // The key of a computer is made of the best luck there is.
        let luck = SecretKey::generate().to_bytes();
        let mut word = [0; Self::BYTES];
        word.copy_from_slice(&luck[..Self::BYTES]);
        Self(word)
    }

    /// Its bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; Self::BYTES] {
        &self.0
    }

    /// The word as whoever may know it reads it.
    pub(super) fn written(&self) -> String {
        digits::written(&self.0)
    }
}

impl FromStr for PartyWord {
    type Err = PartyWordError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        digits::read(text).map(Self).ok_or(PartyWordError)
    }
}

impl fmt::Debug for PartyWord {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("PartyWord").finish_non_exhaustive()
    }
}
