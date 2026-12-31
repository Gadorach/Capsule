use super::PrizeShelf;

/// The mods that the server gives.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GivenMods {
    /// Those that only the winners of the tournaments have.
    pub prizes: PrizeShelf,
    /// Those that everybody has.
    pub gifts: PrizeShelf,
}
