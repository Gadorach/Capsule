use serde::{Deserialize, Serialize};

/// What a projectile leaves where it comes to what pulls the projectiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PulledEnd {
    /// Nothing.
    #[default]
    Vanishes,
    /// What it leaves where it strikes something.
    Bursts,
    /// What it leaves once it has lasted its ticks.
    Ends,
}

impl PulledEnd {
    /// Whether it leaves nothing.
    #[must_use]
    pub fn vanishes(&self) -> bool {
        *self == Self::Vanishes
    }
}
