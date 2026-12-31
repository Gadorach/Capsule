use serde::{Deserialize, Serialize};

/// How a quick step to a side goes around the target.
///
/// Without any of its values, a step to a side goes straight aside.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Circling {
    /// Distance of the target below which a step ahead goes on straight.
    pub near_distance: f32,
    /// Distance of the target beyond which it uses `far_angle`.
    pub far_distance: f32,
    /// How much a step to a side comes closer to the target, in degrees.
    pub angle: f32,
    /// How much a step to a side comes closer to a target that is far, in degrees.
    pub far_angle: f32,
}
