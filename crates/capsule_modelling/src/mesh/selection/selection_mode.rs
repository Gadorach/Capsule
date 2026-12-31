/// What the player selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum SelectionMode {
    /// Vertices.
    #[default]
    Vertices,
    /// Edges.
    Edges,
    /// Faces.
    Faces,
}
