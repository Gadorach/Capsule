use capsule_content::layer::DefinitionKey;

use super::panels::{Departure, LineDialog, NewScriptDialog};

/// What the player is asked.
#[derive(Debug, Clone)]
pub(super) enum OpenDialog {
    /// What a new script is.
    New(NewScriptDialog),
    /// To which line to go.
    Line(LineDialog),
    /// Whether a script goes away.
    Delete(DefinitionKey),
    /// What becomes of what is not saved.
    Unsaved(Departure),
}
