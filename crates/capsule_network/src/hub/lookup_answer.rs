use crate::account::PublicKey;

/// What whoever keeps the names answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookupAnswer {
    /// Who has the name.
    Known(PublicKey),
    /// Nobody has it.
    Unknown,
    /// Nobody tells.
    Silent,
}
