/// What a gesture is kept to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GestureConstraint {
    /// It follows the mouse on the screen.
    #[default]
    Free,
    /// It follows an axis: X, Y or Z.
    Axis(usize),
    /// It follows the two other axes.
    Plane(usize),
}

impl GestureConstraint {
    /// Whether an axis can change.
    #[must_use]
    pub const fn allows(self, axis: usize) -> bool {
        match self {
            Self::Free => true,
            Self::Axis(only) => only == axis,
            Self::Plane(still) => still != axis,
        }
    }
}
