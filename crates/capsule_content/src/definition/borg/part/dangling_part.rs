use serde::{Deserialize, Serialize};

/// How a part dangles from the body.
///
/// Its end falls and lags behind the body, and the part only turns around the first axis of its joint.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DanglingPart {
    /// Distance from its place to its end, which its second axis points to.
    pub length: f32,
    /// Where its end is at first, along the axes of the joint.
    pub first_end: [f32; 3],
    /// Place its end stays around, along the axes of the joint.
    pub centre: [f32; 3],
    /// Largest distance from that place to its end.
    pub reach: f32,
    /// What moves its end at each tick, along the axes of the root joint.
    pub push: [f32; 3],
}
