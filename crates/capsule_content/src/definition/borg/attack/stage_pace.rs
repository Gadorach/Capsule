use serde::{Deserialize, Serialize};

/// How fast a sequence goes during a stage, 1 being its own pace and 0 a stop.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StagePace {
    /// Pace unless something else applies.
    pub usual: f32,
    /// Pace once the first number of the sequence is no longer zero.
    pub marked: Option<f32>,
    /// Ticks after which that number no longer counts, until the next sequence, or nothing when it always does.
    pub marked_ticks: Option<f32>,
    /// Whether that pace waits for the last pose of the previous clip to have gone.
    pub after_blending: bool,
    /// Pace once the first number of the sequence is below zero.
    pub ended: Option<f32>,
    /// Pace once the last pose of the previous clip has gone.
    pub blended: Option<f32>,
    /// Pace of a unit that follows no target.
    pub blind: Option<f32>,
    /// Pace once the first number of the sequence is no longer zero, as long as the unit does not look at its target.
    pub unaimed: Option<f32>,
    /// What the pace wins each time the clip has started again in the stage.
    pub loop_gain: f32,
    /// Pace as long as the second number of the sequence is not zero.
    pub linked: Option<f32>,
    /// Ticks after which that number no longer counts, until the next sequence, or nothing when it always does.
    ///
    /// Pressing buttons makes them more when it makes the stage longer.
    pub linked_ticks: Option<f32>,
}

impl Default for StagePace {
    fn default() -> Self {
        Self {
            usual: 1.0,
            marked: None,
            marked_ticks: None,
            after_blending: false,
            ended: None,
            blended: None,
            blind: None,
            unaimed: None,
            loop_gain: 0.0,
            linked: None,
            linked_ticks: None,
        }
    }
}
