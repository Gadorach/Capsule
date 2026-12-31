use glam::Vec3;

use super::Approach;
use crate::contact::ConvexVolume;

/// Where one of the hits of a striker is.
pub(super) struct StrikerVolume {
    /// Everything it goes through during the tick.
    pub(super) volume: ConvexVolume,
    /// Its centre at the end of the tick.
    pub(super) centre: Vec3,
    pub(super) movement: Vec3,
    /// How it comes at what only guards one side, or nothing when even that stops it from everywhere.
    pub(super) approach: Option<Approach>,
    /// The place it strikes only the nearest thing from, when it does not strike everything it touches.
    pub(super) nearest_to: Option<Vec3>,
    /// Whether it strikes nothing but units, and even those that nothing can strike for now.
    pub(super) strikes_only_units: bool,
}
