use super::PieceName;

/// A piece of a screen that the player can change.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScreenPiece {
    /// A piece of a file that the script shows.
    OfFile(PieceName),
    /// A piece of the contents of the screen, by its name.
    Added(String),
}

impl ScreenPiece {
    /// The piece of a file it is, when the script shows it.
    pub const fn of_file(&self) -> Option<&PieceName> {
        match self {
            Self::OfFile(name) => Some(name),
            Self::Added(_) => None,
        }
    }
}

impl From<PieceName> for ScreenPiece {
    fn from(name: PieceName) -> Self {
        Self::OfFile(name)
    }
}
