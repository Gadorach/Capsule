/// Where a match is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MatchPlace {
    /// Its round.
    pub round: usize,
    /// Its rank in the round.
    pub rank: usize,
}
