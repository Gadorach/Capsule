use glam::Vec3;

/// The sphere by which something stands on what carries it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Foot {
    pub(crate) centre: Vec3,
    /// Where its centre was a tick ago.
    pub(crate) before: Vec3,
    pub(crate) radius: f32,
}
