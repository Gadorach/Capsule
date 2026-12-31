use serde::{Deserialize, Serialize};

use super::SequenceStep;

/// Clips that follow one another, with what happens during them.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SequenceDefinition {
    /// The steps, in order.
    pub steps: Vec<SequenceStep>,
    /// Position of the step that follows the last one, or nothing to stop there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeats_from: Option<usize>,
}
