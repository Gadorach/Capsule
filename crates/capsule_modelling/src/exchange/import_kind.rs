/// What the surfaces of a file become in a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportKind {
    /// They are added to those of the model.
    Addition,
    /// They take the place of those of the parts they go to, each one changing the surface that has its name.
    Replacement,
}
