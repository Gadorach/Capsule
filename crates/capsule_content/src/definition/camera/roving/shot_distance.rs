use serde::{Deserialize, Serialize};

/// How far from its unit a camera is put.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShotDistance {
    /// The distance, in farthest distances of the borg.
    pub usual: f32,
    /// What it is sometimes multiplied by.
    pub far: f32,
    /// One time out of how many it is, 0 being never.
    pub far_chance: u32,
}
