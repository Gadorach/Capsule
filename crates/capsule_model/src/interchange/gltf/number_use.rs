use gltf::json::buffer::Target;

/// What a list of numbers is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NumberUse {
    /// Where the corners of a surface are, whose limits are written.
    Place,
    /// Something else about the corners of a surface.
    Corner,
    /// When the keys of a movement are, whose limits are written.
    Moment,
    /// Anything that is not drawn.
    Value,
}

impl NumberUse {
    /// Whether the limits of the numbers are written.
    pub(super) const fn has_limits(self) -> bool {
        matches!(self, Self::Place | Self::Moment)
    }

    /// What the graphics card has them for, if it has them.
    pub(super) const fn target(self) -> Option<Target> {
        match self {
            Self::Place | Self::Corner => Some(Target::ArrayBuffer),
            Self::Moment | Self::Value => None,
        }
    }
}
