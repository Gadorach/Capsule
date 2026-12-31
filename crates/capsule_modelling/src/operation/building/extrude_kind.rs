/// What is extruded together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ExtrudeKind {
    /// Everything that is selected.
    #[default]
    Region,
    /// Each face for itself.
    EachFace,
}
