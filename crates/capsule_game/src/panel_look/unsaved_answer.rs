/// What the player does with changes that are not written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsavedAnswer {
    /// Write them, then go.
    Save,
    /// Go without them.
    Discard,
    /// Stay.
    Stay,
}
