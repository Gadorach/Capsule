use super::{KeyTrack, Moment};

/// Which key it is among those of a movement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct KeyPlace {
    /// What it belongs to.
    pub track: KeyTrack,
    /// Its moment.
    pub moment: Moment,
}
