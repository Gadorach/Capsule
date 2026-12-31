use super::ModelQuestion;

/// What the player asks the game from the editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelRequest {
    /// Leave the editor, nothing being lost.
    Close,
    /// Choose a file.
    Ask(ModelQuestion),
}
