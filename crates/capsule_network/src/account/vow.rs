use std::fmt;

use serde::{Deserialize, Serialize};

use super::digits;

/// What a player gives to another one to be their friend, which nobody else can write.
///
/// It is shown to who has given it, whose computer may not know its friends any more.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Vow([u8; Self::BYTES]);

/// A text cannot be a vow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a vow is written with the digits of {} bytes", Vow::BYTES)]
pub struct VowError;

impl Vow {
    /// Bytes of a vow.
    const BYTES: usize = 64;

    #[cfg(feature = "transport")]
    pub(super) const fn new(bytes: [u8; Self::BYTES]) -> Self {
        Self(bytes)
    }

    /// Its bytes.
    #[cfg(feature = "transport")]
    pub(super) const fn as_bytes(&self) -> &[u8; Self::BYTES] {
        &self.0
    }
}

impl TryFrom<String> for Vow {
    type Error = VowError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        digits::read(&text).map(Self).ok_or(VowError)
    }
}

impl From<Vow> for String {
    fn from(vow: Vow) -> Self {
        digits::written(&vow.0)
    }
}

impl fmt::Debug for Vow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Vow").finish_non_exhaustive()
    }
}
