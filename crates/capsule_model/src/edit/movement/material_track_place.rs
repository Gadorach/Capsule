use serde::{Deserialize, Serialize};

use crate::scene::MaterialChannel;

/// Which track it is among those of the materials of a movement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MaterialTrackPlace {
    /// The material: its position in the model.
    pub material: usize,
    /// What it changes of the material.
    pub channel: MaterialChannel,
}
