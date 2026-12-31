use crate::model_editor::files::OpenedQuestion;

/// What the player asks the bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolBarRequest {
    /// Choose another model.
    Open,
    /// Write what has been changed.
    Save,
    /// Go back to the model without any change.
    Restore,
    /// Choose a file.
    Ask(OpenedQuestion),
}
