use serde::{Deserialize, Serialize};

/// What a field changes in the shots that go through it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShotChange {
    /// They speed up.
    Faster,
    /// They slow down.
    Slower,
    /// They grow, and do more damage.
    Larger,
    /// They shrink, and do less damage.
    Smaller,
}
