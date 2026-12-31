use crate::interface::InterfaceTexts;

/// What became of the changes the last time they were written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveNotice {
    /// The game has them.
    Saved,
    /// They could not be written.
    Failed(String),
}

impl SaveNotice {
    /// What the player reads.
    pub fn text<'a>(&'a self, texts: &'a InterfaceTexts) -> &'a str {
        match self {
            Self::Saved => texts.interface("saved"),
            Self::Failed(failure) => failure,
        }
    }
}
