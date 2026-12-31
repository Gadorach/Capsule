use super::UnitId;

/// What a unit can stand on, besides the floor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CarrierId {
    /// The body of another unit.
    Unit(UnitId),
    /// Something that has been shot, by its number.
    Shot(u64),
    /// Something that stands on the stage, by its number.
    Solid(usize),
}
