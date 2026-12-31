use crate::scene::PieceAnimation;

/// A movement of a piece, with the name it is written under.
#[derive(Debug, Clone)]
pub struct NamedMovement<'a> {
    /// Its name.
    pub name: String,
    /// The piece it moves.
    pub piece: usize,
    /// What it does to the joints, by their positions in the piece.
    pub animation: &'a PieceAnimation,
}
