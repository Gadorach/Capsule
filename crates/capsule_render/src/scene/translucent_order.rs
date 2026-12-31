/// In which order the surfaces that let see through them are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TranslucentOrder {
    /// The farthest first.
    #[default]
    FarthestFirst,
    /// As they come in the scene.
    AsListed,
    /// As they come in the scene, among the opaque surfaces, which are not drawn first.
    InTurn,
}
