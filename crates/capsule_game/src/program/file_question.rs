use crate::content_editor::ContentQuestion;
use crate::editor::EditorQuestion;
use crate::model_editor::ModelQuestion;

/// A file or a folder the player chooses.
#[derive(Debug, Clone, PartialEq)]
pub enum FileQuestion {
    /// The image of a disc.
    Disc,
    /// Something that a definition is about to name.
    Content(ContentQuestion),
    /// Something the editor of the menus needs.
    Editor(EditorQuestion),
    /// Something the editor of the models needs.
    Model(ModelQuestion),
}
