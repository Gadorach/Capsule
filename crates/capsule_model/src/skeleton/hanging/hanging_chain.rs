use super::{ChainGuard, ChainLink};

/// Joints that hang one from another, and swing as the model moves.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HangingChain {
    /// The joints, from the one the body holds to the last one.
    pub links: Vec<ChainLink>,
    /// Share of the movement of the model that they make at once.
    pub follow_share: f32,
    /// The same share while the model rises in the air, when it is another one.
    pub rising_share: Option<f32>,
    /// Height above the ground that they keep, or nothing when the ground does not stop them.
    pub clearance: Option<f32>,
    /// What they stay out of.
    pub guards: Vec<ChainGuard>,
}

impl HangingChain {
    /// Share of the movement of the model that the joints make at once.
    pub(super) fn share_of(&self, rises: bool) -> f32 {
        self.rising_share.filter(|_| rises).unwrap_or(self.follow_share)
    }
}
