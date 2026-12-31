use serde::{Deserialize, Serialize};

/// A way of showing a unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RovingShot {
    /// The camera stays where it is.
    Still,
    /// It comes nearer.
    Approach,
    /// It goes by.
    Travel,
    /// It stays in front of the unit.
    Beside,
    /// It looks from above.
    Drift,
}
