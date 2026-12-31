use serde::{Deserialize, Serialize};

/// Why a computer cannot use an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SignInRefusal {
    /// No account has this name.
    UnknownAccount,
    /// The password is not the one of the account.
    WrongPassword,
    /// Another account has this name.
    TakenName,
    /// The account is now used on another computer.
    UsedElsewhere,
    /// Too many accounts have just been made, and this one can be made later.
    Crowded,
}
