use serde::{Deserialize, Serialize};

use super::{Facing, Place};
use crate::definition::common::left_out::is_unset;

/// How a unit comes.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StartPlan {
    /// Where it comes.
    pub place: Place,
    /// Whether a borg that only comes back at the places of the stage starts at one of them too.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub keeps_to_stage: bool,
    /// Height of a unit that comes near another one, 0 meaning on the ground.
    #[serde(skip_serializing_if = "is_unset")]
    pub height: f32,
    /// Where it looks.
    pub facing: Facing,
    /// Number of the way it appears.
    pub arrival: u32,
}
