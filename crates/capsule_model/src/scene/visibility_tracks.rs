use crate::animation::Track;

/// When a joint shows its surfaces.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VisibilityTracks {
    /// Whether the joint alone is shown, 0 hiding it.
    pub joint: Track,
    /// Whether the joint and everything below it are shown, 0 hiding them.
    pub branch: Track,
}

impl VisibilityTracks {
    /// Whether the joint alone is shown, when this movement decides it.
    #[must_use]
    pub fn shows_joint(&self, frame: f32) -> Option<bool> {
        self.joint.sample(frame).map(|value| value != 0.0)
    }

    /// Whether the joint and everything below it are shown, when this movement decides it.
    #[must_use]
    pub fn shows_branch(&self, frame: f32) -> Option<bool> {
        self.branch.sample(frame).map(|value| value != 0.0)
    }
}
