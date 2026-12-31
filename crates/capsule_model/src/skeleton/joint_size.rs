use glam::Vec3;

/// The size given to a joint and to all it holds, besides the one of its clip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JointSize {
    /// Slot of the joint.
    pub slot: usize,
    /// What its size along each of its axes is multiplied by.
    pub size: Vec3,
}
