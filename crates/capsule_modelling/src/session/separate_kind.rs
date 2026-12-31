/// Which faces become a surface of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SeparateKind {
    /// Those that are selected.
    Selected,
    /// Each group of faces that touch, among those of the surfaces that have a selected one.
    Pieces,
}
