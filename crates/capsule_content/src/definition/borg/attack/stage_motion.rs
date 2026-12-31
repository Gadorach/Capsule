use serde::{Deserialize, Serialize};

/// What a unit moves on during a stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StageMotion {
    /// What it moved on in the stage before, unless its sequence says otherwise.
    #[default]
    Kept,
    /// The floor.
    Ground,
    /// The air, where it falls.
    Air,
    /// The air from the moment its speed takes it upwards, and what it moved on before until then.
    Rising,
}
