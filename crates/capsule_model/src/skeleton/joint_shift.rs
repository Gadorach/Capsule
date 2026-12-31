use glam::Vec3;

/// How far a joint is moved with all it holds, besides its clip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JointShift {
    /// Slot of the joint.
    pub slot: usize,
    /// How far it is moved along the axes of the joint that holds it.
    pub movement: Vec3,
}
