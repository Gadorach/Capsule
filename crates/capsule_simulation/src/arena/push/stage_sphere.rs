use glam::Vec3;

/// A part of a body that the walls and the ceilings keep out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct StageSphere {
    /// Where its centre was a tick ago.
    pub(crate) last: Vec3,
    /// Where its centre is.
    pub(crate) centre: Vec3,
    pub(crate) radius: f32,
}
