/// What a mod does of a definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DefinitionState {
    /// Nothing.
    Untouched,
    /// It changes the one that is there.
    Changed,
    /// It adds it.
    Added,
    /// It takes away the one that is there.
    Removed,
}
