use serde::Deserialize;

/// One of the two words of flags of the strikes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlagWord {
    /// The first one.
    First,
    /// The second one.
    Second,
}
