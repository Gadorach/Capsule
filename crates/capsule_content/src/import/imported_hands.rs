/// The hands of the model a borg shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct ImportedHands {
    /// First of the left ones, when it is not the usual one.
    pub(super) left: Option<usize>,
    /// First of the right ones, when it is not the usual one.
    pub(super) right: Option<usize>,
}
