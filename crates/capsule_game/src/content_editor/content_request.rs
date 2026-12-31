use super::ContentQuestion;
use crate::activity::ContentTrial;
use crate::model_editor::ModelPlace;

/// What the player asks the game from the editor.
#[derive(Debug, Clone)]
pub enum ContentRequest {
    /// Leave the editor, nothing being lost.
    Close,
    /// Let the player choose a file.
    Ask(ContentQuestion),
    /// Play for a while with the definitions as they are.
    Try(ContentTrial),
    /// Show something of a model in its editor.
    Show(ModelPlace),
}
