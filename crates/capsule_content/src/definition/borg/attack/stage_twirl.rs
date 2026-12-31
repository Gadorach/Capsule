use serde::{Deserialize, Serialize};

use super::TwirlMoment;
use crate::definition::audio::RepeatedSound;

/// A joint that turns on itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageTwirl {
    /// Slot of the joint.
    pub joint: usize,
    /// Turn to the left in a tick, in degrees.
    pub turn: f32,
    /// When it turns.
    pub during: TwirlMoment,
    /// What is heard as it turns, from the first tick on.
    #[serde(default)]
    pub sound: Option<RepeatedSound>,
}
