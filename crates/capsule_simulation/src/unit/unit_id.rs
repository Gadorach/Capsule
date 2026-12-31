/// Identifies a unit for the whole battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnitId(pub(crate) usize);

impl UnitId {
    /// The unit at a position among the others.
    #[must_use]
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    /// Position of the unit among the others.
    #[must_use]
    pub const fn index(self) -> usize {
        self.0
    }
}
