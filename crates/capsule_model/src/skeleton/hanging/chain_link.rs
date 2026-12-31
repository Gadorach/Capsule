use glam::Vec3;

/// A joint of a chain, which reaches from the end of the previous one to its own end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChainLink {
    /// Slot of the joint.
    pub slot: usize,
    /// Slot of the joint that decides where it hangs.
    pub holder: usize,
    /// Distance from its start to its end.
    pub length: f32,
    /// Place its end stays around, along the axes of its holder.
    pub centre: Vec3,
    /// Largest distance from that place to its end.
    pub reach: f32,
    /// What moves its end at each tick, along the axes of the root of the model.
    pub push: Vec3,
    /// Direction, along the axes of its holder, that its own first axis stays the closest to.
    pub side: Vec3,
    /// The one of its own axes that goes from its start to its end.
    pub along: Vec3,
}
