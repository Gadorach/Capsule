use serde::{Deserialize, Serialize};

/// Form of a volume, in the space of its joint.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case", deny_unknown_fields)]
pub enum Shape {
    /// Everything near a point.
    Sphere {
        /// Distance from the centre to the surface.
        radius: f32,
    },
    /// Everything near a segment.
    Capsule {
        /// From the centre to an end of the segment.
        half_length: [f32; 3],
        /// Distance from the segment to the surface.
        radius: f32,
    },
    /// Everything in a box.
    Box {
        /// From the centre to the sides, along each axis of the joint.
        half_size: [f32; 3],
    },
    /// A disc with some thickness, which faces the Y axis of the joint.
    Cylinder {
        /// From the centre to each flat side.
        half_height: f32,
        /// From the axis to the round side.
        radius: f32,
    },
    /// Everything near a flat surface with four corners.
    Quad {
        /// From the centre to each corner: the ends of a side, then those of the opposite one in the same direction.
        corners: [[f32; 3]; 4],
        /// Distance from the flat surface to the outside.
        radius: f32,
    },
}

impl Shape {
    /// Distance from the inner form to the surface.
    #[must_use]
    pub const fn radius(&self) -> f32 {
        match self {
            Self::Sphere { radius } | Self::Capsule { radius, .. } | Self::Quad { radius, .. } => *radius,
            Self::Box { .. } | Self::Cylinder { .. } => 0.0,
        }
    }
}
