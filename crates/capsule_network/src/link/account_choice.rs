use crate::account::{AccountKey, PlayerName};

/// The account a computer uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountChoice {
    /// Its name.
    pub name: PlayerName,
    /// What proves that the player is there.
    pub key: AccountKey,
    /// Whether the player makes it.
    pub is_new: bool,
    /// Whether this computer has already used it, so that nobody has to tell that it exists.
    pub is_known: bool,
}
