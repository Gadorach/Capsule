use glam::Vec2;

/// The point of a flat picture that is at the origin of its scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PictureAnchor {
    /// Its upper left corner.
    #[default]
    Corner,
    /// Its middle.
    Middle,
    /// The middle of its left side.
    Side,
}

impl PictureAnchor {
    /// Where it is from the upper left corner, in shares of the width and of the height.
    pub(crate) const fn share(self) -> Vec2 {
        match self {
            Self::Corner => Vec2::ZERO,
            Self::Middle => Vec2::splat(0.5),
            Self::Side => Vec2::new(0.0, 0.5),
        }
    }
}
