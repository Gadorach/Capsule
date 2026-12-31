use serde::{Deserialize, Serialize};

/// Pieces that rush to the centre from every side, each one starting again from elsewhere once it is there.
///
/// Chance chooses each number between two limits.
/// Each piece points at the centre along its X axis, and shows its Z axis to the camera, unless its size is steady.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EffectGather {
    /// Position of the piece in the scene.
    pub piece: usize,
    /// Moment of its colours, or nothing for the one that has the number of its team.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame: Option<f32>,
    /// Number of pieces.
    pub count: usize,
    /// Pieces that appear in each tick until there are all of them, or nothing for all of them at once.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arrivals: Option<usize>,
    /// Limits of the angles chance turns their way by, around the X axis of the effect then around its Y axis.
    ///
    /// They come from anywhere when there are none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub angles: Option<[[f32; 2]; 2]>,
    /// Distance from the centre they appear at together with the effect.
    pub first_distances: [f32; 2],
    /// Distance from the centre they appear at afterwards.
    pub distances: [f32; 2],
    /// Distance they cover in a tick.
    pub speed: f32,
    /// What their size is multiplied by, for pieces that keep it and the axes of the stage on their way.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steady_size: Option<f32>,
    /// What their length is multiplied by.
    pub lengths: [f32; 2],
    /// What their width is multiplied by when they appear, all of which they lose on their way.
    pub widths: [f32; 2],
    /// Share of them that each tick adds to what is seen, once they have appeared.
    pub appearing: f32,
    /// Whether those on their way still go to the centre once nothing makes the effect any more.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub finishes: bool,
}
