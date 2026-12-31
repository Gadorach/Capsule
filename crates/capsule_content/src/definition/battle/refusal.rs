use serde::{Deserialize, Serialize};

/// Something a unit the machine plays never does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// Shoot.
    Shot,
    /// Strike.
    Strike,
    /// Shoot because its target cannot defend itself.
    QuickShot,
    /// Strike because an enemy cannot defend itself.
    QuickStrike,
    /// Avoid what comes to it.
    Dodge,
    /// Join another unit of its team.
    Assist,
}
