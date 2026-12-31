use serde::{Deserialize, Serialize};

/// The sequence a stage starts when the target is low.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageLowSequence {
    /// Direction of the target under which it counts, in degrees above the horizon.
    pub below: f32,
    /// The sequence.
    pub sequence: String,
}
