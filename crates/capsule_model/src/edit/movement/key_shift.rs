use serde::{Deserialize, Serialize};

use crate::animation::{Interpolation, Keyframe};

/// What is added to a key.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct KeyShift {
    /// Added to its moment, in frames.
    pub frame: f32,
    /// Added to its value.
    pub value: f32,
    /// Added to the slope of the curve that arrives at it.
    pub arriving: f32,
    /// Added to the slope of the curve that leaves it.
    pub leaving: f32,
    /// How the value travels to the next key now, or nothing when it is as before.
    pub interpolation: Option<Interpolation>,
}

impl KeyShift {
    /// What goes from a key to another one.
    pub(super) fn between(old: &Keyframe, new: &Keyframe) -> Self {
        Self {
            frame: new.frame - old.frame,
            value: new.value - old.value,
            arriving: new.arriving - old.arriving,
            leaving: new.leaving - old.leaving,
            interpolation: Some(new.interpolation).filter(|way| *way != old.interpolation),
        }
    }

    /// The key once it has changed.
    pub(super) fn apply(&self, key: &Keyframe) -> Keyframe {
        Keyframe {
            frame: key.frame + self.frame,
            value: key.value + self.value,
            arriving: key.arriving + self.arriving,
            leaving: key.leaving + self.leaving,
            interpolation: self.interpolation.unwrap_or(key.interpolation),
        }
    }
}
