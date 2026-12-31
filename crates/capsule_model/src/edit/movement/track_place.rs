use serde::{Deserialize, Serialize};

use crate::animation::JointChannel;

/// Which track it is among those of a movement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TrackPlace {
    /// The joint: its position in the part, or its slot in the movements of a body.
    pub joint: usize,
    /// What it changes of the joint.
    pub channel: JointChannel,
}
