/// What is taken away with what is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeleteKind {
    /// The vertices, with everything that uses them.
    Vertices,
    /// The edges, with their faces.
    Edges,
    /// The faces, with the edges and the vertices that only they use.
    Faces,
    /// The faces, their edges staying.
    OnlyFaces,
}

impl DeleteKind {
    /// Every kind.
    pub const ALL: [Self; 4] = [Self::Vertices, Self::Edges, Self::Faces, Self::OnlyFaces];
}
