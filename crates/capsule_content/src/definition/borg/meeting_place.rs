use serde::{Deserialize, Serialize};

/// Where a borg goes to become one with another one, from the ground halfway between them.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MeetingPlace {
    /// Height, in heights of the borg that does not lead.
    pub heights: f32,
    /// What is added to this height.
    pub lift: f32,
    /// Distance ahead.
    pub ahead: f32,
    /// Whether what is ahead is the target of the one that leads, instead of the way between those the two face.
    pub faces_target: bool,
}
