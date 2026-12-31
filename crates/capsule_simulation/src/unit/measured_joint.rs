use glam::{Mat3, Vec3};

/// What the routines of a borg know of one of its joints after the last tick.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct MeasuredJoint {
    /// How far it has gone along its own axes, in the size of the model.
    pub(crate) stride: Vec3,
    /// Its axes in the world, as long as the unit is large.
    pub(crate) axes: Mat3,
}
