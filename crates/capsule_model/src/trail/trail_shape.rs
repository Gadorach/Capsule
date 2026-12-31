use glam::Vec3;

/// What a trail goes through, and for how long.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrailShape {
    /// Its two ends, relative to what they are tied to.
    pub ends: [Vec3; 2],
    /// Ticks after which it leaves a place.
    pub length: usize,
    /// Whether it goes with the whole of what leaves it, so that only the movement of a part shows it.
    pub follows_base: bool,
    /// Whether its ends lie across the way of what leaves it, whatever its turns.
    pub lies_across: bool,
}
