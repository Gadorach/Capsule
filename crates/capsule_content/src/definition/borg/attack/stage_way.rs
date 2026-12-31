use serde::{Deserialize, Serialize};

/// The way a unit goes in a stage, which is the range of the attack without any target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StageWay {
    /// The distance to the target on the ground.
    #[default]
    Target,
    /// The distance to the target in space.
    Gap,
    /// The longest of the range and of the distance to the target on the ground.
    Farthest,
    /// The longest of the range and of the distance to the target in space.
    FarthestGap,
    /// The shortest of the range and of the distance to the target on the ground.
    Nearest,
    /// The shortest of the range and of the distance to the target in space.
    NearestGap,
    /// The range of the attack.
    Range,
}
