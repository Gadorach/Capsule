use serde::{Deserialize, Serialize};

/// When a unit follows its target during a stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StageTracking {
    /// Never.
    #[default]
    Never,
    /// All the time.
    Always,
    /// While the sequence tells the unit to aim.
    Aims,
    /// While the target is out of the reach of its upper body.
    BeyondTorso,
    /// While the sequence tells the unit to aim up or down.
    Tilts,
    /// While the target is out of the reach of the upper body.
    Behind,
    /// While the attack button is held.
    Held,
}
