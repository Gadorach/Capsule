/// A simple shape to start from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ShapeKind {
    /// A flat square.
    Plane,
    /// A box with equal sides.
    #[default]
    Cube,
    /// A flat disc.
    Circle,
    /// A ball made of rings.
    Sphere,
    /// A ball made of equal triangles.
    RoundSphere,
    /// A tube with both of its ends.
    Cylinder,
    /// A disc that ends in a point.
    Cone,
    /// A ring with a round section.
    Torus,
}

impl ShapeKind {
    /// Every kind.
    pub const ALL: [Self; 8] = [
        Self::Plane,
        Self::Cube,
        Self::Circle,
        Self::Sphere,
        Self::RoundSphere,
        Self::Cylinder,
        Self::Cone,
        Self::Torus,
    ];

    /// Whether the number of its sides can be chosen.
    #[must_use]
    pub const fn has_sides(self) -> bool {
        !matches!(self, Self::Plane | Self::Cube)
    }
}
