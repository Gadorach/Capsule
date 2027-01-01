use std::str::FromStr;

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use super::{PartyWord, PartyWordError};
use crate::account::{PublicKey, PublicKeyError, digits};

/// What is between both parts of a pass that is written.
const SEPARATOR: char = '.';
/// Bytes of the name of a party.
const NAME_BYTES: usize = 16;

/// What lets whoever has it go into a party, without being the friend of anybody there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartyPass {
    /// The computer that keeps the party, which is the server or the one of its first player.
    pub host: PublicKey,
    /// What they are told.
    pub word: PartyWord,
}

/// A text cannot be a pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PartyPassError {
    /// It has a single part.
    #[error("a pass is a key and a word with `{SEPARATOR}` between them")]
    Incomplete,
    /// Its first part is wrong.
    #[error(transparent)]
    Host(#[from] PublicKeyError),
    /// Its second part is wrong.
    #[error(transparent)]
    Word(#[from] PartyWordError),
}

impl PartyPass {
    /// The pass as a text, which nobody else than those who are to come may read.
    #[must_use]
    pub fn written(&self) -> String {
        format!("{}{SEPARATOR}{}", self.host, self.word.written())
    }

    /// A name for the party that everybody may read, which is the same for all those who are there.
    #[must_use]
    pub fn party_name(&self) -> String {
        let digest = Sha256::new()
            .chain_update(self.host.as_bytes())
            .chain_update(self.word.as_bytes())
            .finalize();
        digits::written(&digest[..NAME_BYTES])
    }
}

impl FromStr for PartyPass {
    type Err = PartyPassError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (host, word) = text.split_once(SEPARATOR).ok_or(PartyPassError::Incomplete)?;
        Ok(Self {
            host: host.parse()?,
            word: word.parse()?,
        })
    }
}

#[cfg(all(test, feature = "transport"))]
mod tests {
    use super::*;

    /// Most characters that Discord takes for what somebody who joins a party is given.
    const MOST_CHARACTERS: usize = 128;

    fn pass() -> PartyPass {
        PartyPass {
            host: PublicKey::new([7; PublicKey::BYTES]),
            word: PartyWord::draw(),
        }
    }

    #[test]
    fn a_pass_is_read_as_it_is_written() {
        let pass = pass();
        let text = pass.written();
        assert!(text.len() <= MOST_CHARACTERS);
        assert_eq!(text.parse(), Ok(pass));
        assert_eq!("0707".parse::<PartyPass>(), Err(PartyPassError::Incomplete));
        assert_eq!("0707.07".parse::<PartyPass>(), Err(PublicKeyError.into()));
        let (host, _) = text.split_once(SEPARATOR).expect("two parts");
        assert_eq!(
            format!("{host}.07").parse::<PartyPass>(),
            Err(PartyWordError.into())
        );
    }

    #[test]
    fn neither_the_name_of_a_party_nor_what_is_logged_tells_its_word() {
        let pass = pass();
        let word = pass.word.written();
        assert_ne!(word, self::pass().word.written());
        assert!(!pass.party_name().contains(&word) && !format!("{pass:?}").contains(&word));
        assert_eq!(pass.party_name(), pass.party_name());
        assert_ne!(pass.party_name(), self::pass().party_name());
    }
}
