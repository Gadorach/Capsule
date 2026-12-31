use super::UnitId;

/// Something that a hit can reach, or that a unit can aim at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Struck {
    /// A unit.
    Unit(UnitId),
    /// Something that a unit has shot, by its number among everything that has been shot.
    Thing(u64),
    /// Something that stands on the stage, by its position among the obstacles.
    Obstacle(usize),
    /// A decoration of the stage, by its position among those that can be hit.
    Decor(usize),
}

impl Struck {
    /// The unit it is, if it is one.
    pub(crate) const fn as_unit(self) -> Option<UnitId> {
        match self {
            Self::Unit(unit) => Some(unit),
            Self::Thing(_) | Self::Obstacle(_) | Self::Decor(_) => None,
        }
    }
}
