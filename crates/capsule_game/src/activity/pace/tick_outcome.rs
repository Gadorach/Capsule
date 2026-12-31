/// What becomes of a tick whose time has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TickOutcome {
    /// The game has gone on.
    Run,
    /// Nothing has happened, since somebody else has not told yet what they do during it.
    Awaited,
}
