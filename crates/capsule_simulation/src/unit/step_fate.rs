/// What a step of a sequence does in a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StepFate {
    /// Its clip goes on.
    Plays,
    /// Its clip stays where it is, because the step counts ticks or because the sequence is over with it.
    Holds,
    /// The sequence was already over.
    Over,
    /// Another step takes its place.
    Ends,
}
