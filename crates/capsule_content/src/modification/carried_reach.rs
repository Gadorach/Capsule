/// What a mod that is only in memory can change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CarriedReach {
    /// Everything that a mod can, since nobody plays without it.
    Everything,
    /// Nothing that is already there, since some do not have it: it only adds what has to be chosen.
    Additions,
}
