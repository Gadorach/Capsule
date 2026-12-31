use capsule_audio::mixer::Levels;
use capsule_render::model::ModelStore;

use crate::activity::GameSession;
use crate::drawing::PictureLayout;
use crate::editor::EditorFolders;
use crate::interface::InterfaceTexts;

/// What the editors work on.
#[derive(Debug)]
pub struct WorkshopView<'a> {
    /// The game.
    pub session: &'a mut GameSession,
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// Where the picture of the game is in the window.
    pub layout: PictureLayout,
    /// Where the editors write.
    pub folders: &'a EditorFolders,
    /// Where the models go.
    pub models: &'a ModelStore,
    /// How loud each kind of sound is, or nothing when nothing is heard.
    pub levels: Option<Levels>,
    /// Whether the content of the game, or what is tried, is being read.
    pub is_loading: bool,
}
