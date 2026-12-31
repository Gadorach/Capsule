use super::OpenedQuestion;

/// A file of the player the editor of the models needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelQuestion {
    /// Something for the model that is open.
    Opened(OpenedQuestion),
    /// A model that is added to those of the game.
    NewModel,
}
