use glam::{Vec2, Vec3, Vec4};

use crate::mesh::JOINTS_PER_VERTEX;

/// The numbers of a corner, which tell it from the others.
pub(crate) type CornerKey = [u32; 20];

/// One corner of a surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ExchangeCorner {
    /// Position in the space of the surface.
    pub(crate) position: Vec3,
    /// Direction the surface faces, or nothing when the file does not say it.
    pub(crate) normal: Option<Vec3>,
    /// Texture coordinates, going down.
    pub(crate) coordinates: Vec2,
    /// Colour and opacity, as a screen shows them.
    pub(crate) colour: Vec4,
    /// What moves it, by position in the bindings of the surface.
    pub(crate) bindings: [u16; JOINTS_PER_VERTEX],
    /// Share of each one.
    pub(crate) weights: [f32; JOINTS_PER_VERTEX],
}

impl ExchangeCorner {
    /// Shares of a corner that only the first binding moves.
    pub(crate) const WHOLE_WEIGHT: [f32; JOINTS_PER_VERTEX] = [1.0, 0.0, 0.0, 0.0];

    /// What two corners share only when they are the same.
    pub(crate) fn key(&self) -> CornerKey {
        let normal = self.normal.unwrap_or_default();
        let mut key = [0; _];
        let numbers = (self.position.to_array().into_iter())
            .chain(normal.to_array())
            .chain(self.coordinates.to_array())
            .chain(self.colour.to_array())
            .chain(self.weights)
            .map(f32::to_bits)
            .chain(self.bindings.map(u32::from));
        for (place, number) in key.iter_mut().zip(numbers) {
            *place = number;
        }
        key
    }
}
