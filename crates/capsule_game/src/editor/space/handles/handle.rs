use capsule_modelling::transform::GestureConstraint;

/// A part of what the mouse takes on a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    /// The one of an axis, X being 0.
    Axis(usize),
    /// The one of the whole piece.
    Middle,
}

impl Handle {
    /// What the gesture that starts there is kept to.
    pub const fn constraint(self) -> GestureConstraint {
        match self {
            Self::Axis(axis) => GestureConstraint::Axis(axis),
            Self::Middle => GestureConstraint::Free,
        }
    }
}
