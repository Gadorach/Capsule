use crate::model_editor::HeldKeys;
use crate::model_editor::catalogue::CatalogueChoice;

/// Where the player goes from a model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Departure {
    /// To another model, and to keys of it if there are some.
    Model(CatalogueChoice, Option<HeldKeys>),
    /// Out of the editor.
    Outside,
}
