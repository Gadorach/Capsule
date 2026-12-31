use std::path::Path;

use capsule_content::library::ContentLibrary;
use capsule_render::model::ModelStore;

use crate::editor::EditedMod;
use crate::interface::InterfaceTexts;

/// What the editor needs from the game.
#[derive(Debug, Clone, Copy)]
pub struct ModelEditorView<'a> {
    /// Everything the game knows.
    pub library: &'a ContentLibrary,
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// Where the models go.
    pub models: &'a ModelStore,
    /// The folder of the mods of the player.
    pub mods: &'a Path,
    /// The one that receives the changes.
    pub receiver: &'a EditedMod,
}
