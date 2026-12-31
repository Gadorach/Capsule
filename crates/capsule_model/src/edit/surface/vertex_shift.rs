use glam::{Vec2, Vec3, Vec4};
use serde::{Deserialize, Serialize};

/// What is added to a vertex.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct VertexShift {
    /// Added to its position.
    pub position: Vec3,
    /// Added to its normal.
    pub normal: Vec3,
    /// Added to its place on the image.
    pub coordinates: Vec2,
    /// Added to its colour and its opacity.
    pub colour: Vec4,
    /// Added to the shares of the joints that carry it, which are given by their positions in its part.
    pub weights: Vec<(u16, f32)>,
}

impl VertexShift {
    /// Whether it changes nothing.
    #[must_use]
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shift_changes_something_or_not() {
        assert!(VertexShift::default().is_none());
        let shift = VertexShift {
            weights: vec![(2, 0.5)],
            ..VertexShift::default()
        };
        assert!(!shift.is_none());
    }
}
