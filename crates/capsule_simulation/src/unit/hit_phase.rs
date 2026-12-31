/// Where one of the hits of a swing is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HitPhase {
    /// It has not started.
    Waiting,
    /// It strikes for the first time.
    Starting,
    /// It goes on striking.
    Striking,
    /// It does not strike any more.
    Over,
}
