use glam::Vec3;

/// A light that shines from infinitely far away.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ExchangeLight {
    /// The node that holds it.
    pub(crate) node: usize,
    /// Direction it shines along, in the space of the node.
    pub(crate) direction: Vec3,
    /// Colour.
    pub(crate) colour: Vec3,
    /// Strength, in the unit of the format.
    pub(crate) intensity: f32,
}
