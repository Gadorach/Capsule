use serde::{Deserialize, Serialize};

/// Where the speed of a unit goes during a stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StageHeading {
    /// Where the unit looks.
    #[default]
    Facing,
    /// To the target, wherever the unit looks.
    Target,
    /// The opposite of where the unit looks.
    Back,
    /// The opposite of where the unit looks, its clip still taking it ahead.
    Backwards,
    /// Where it already went.
    Kept,
    /// Where it already went, turning to the target.
    Homing,
}
