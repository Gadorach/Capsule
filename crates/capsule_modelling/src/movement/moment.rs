use std::cmp::Ordering;

/// Largest difference between the moments of two keys that are the same one, in frames.
const SAME_MOMENT: f32 = 1.0e-3;

/// A moment of a movement, in frames, which can be sorted.
#[derive(Debug, Clone, Copy)]
pub struct Moment(pub f32);

impl Moment {
    /// Whether a key of this moment is the one of a frame.
    #[must_use]
    pub fn is_at(self, frame: f32) -> bool {
        (self.0 - frame).abs() <= SAME_MOMENT
    }
}

impl PartialEq for Moment {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Moment {}

impl PartialOrd for Moment {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Moment {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}
