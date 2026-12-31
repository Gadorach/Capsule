use crate::screen::{Scope, ScreenPiece};

/// The piece the player works on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedPiece {
    /// Which one it is.
    pub piece: ScreenPiece,
    /// Where what changes in it counts, when it comes from a file that the script shows.
    pub scope: Scope,
}
