use serde::{Deserialize, Serialize};

use super::{MaterialAnimation, MaterialProperty};
use crate::animation::Track;

/// One of the numbers that a movement changes of a material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MaterialChannel {
    /// What it is.
    pub property: MaterialProperty,
    /// Which of its numbers: 0 for red, 1 for green and 2 for blue, or 0 for across and 1 for down.
    pub axis: usize,
}

impl MaterialChannel {
    /// Its keys, unless it is of a texture that does not change.
    #[must_use]
    pub fn track(self, animation: &MaterialAnimation) -> Option<&Track> {
        self.property.tracks(animation).get(self.axis)
    }

    /// Its keys, to change them.
    pub fn track_mut(self, animation: &mut MaterialAnimation) -> Option<&mut Track> {
        self.property.tracks_mut(animation).get_mut(self.axis)
    }
}
