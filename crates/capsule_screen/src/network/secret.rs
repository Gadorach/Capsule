use std::fmt;

/// Something the player writes that nothing shows, not even the log.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    /// Keeps what the player has written.
    #[must_use]
    pub const fn new(text: String) -> Self {
        Self(text)
    }

    /// What the player has written.
    #[must_use]
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Secret").finish_non_exhaustive()
    }
}
