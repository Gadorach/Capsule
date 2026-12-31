use crate::exchange::InputFrame;

/// What the computer of a place plays during a tick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlacePlay {
    /// Its first inputs have not had the time to come to anybody.
    Quiet,
    /// What its players do.
    Frame(InputFrame),
    /// Nothing any more, since it has left.
    Gone,
}
