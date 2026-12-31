use glam::Quat;

/// A turn added to a joint, besides the one of its clip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JointTurn {
    /// Slot of the joint.
    pub slot: usize,
    /// Rotation along the axes of the joint, or of the joint that holds it.
    pub rotation: Quat,
    /// Whether the joint turns around the one that holds it, and not on itself.
    pub is_around_holder: bool,
}
