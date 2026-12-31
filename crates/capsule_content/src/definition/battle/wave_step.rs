use serde::{Deserialize, Serialize};

use super::WaveAct;

/// Something that happens during a battle, once what comes before it in its list is done.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaveStep {
    /// Ticks before looking at the units of the team.
    #[serde(default)]
    pub delay: u32,
    /// Ticks to wait once there are few enough units.
    #[serde(default)]
    pub wait: u32,
    /// Most ordinary units the team can have for the step to happen.
    pub most_units: u32,
    /// Most special units the team can have for the step to happen.
    pub most_special: u32,
    /// What happens.
    #[serde(flatten)]
    pub act: WaveAct,
}
