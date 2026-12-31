use capsule_audio::mixer::Levels;
use capsule_content::library::ContentLibrary;
use capsule_render::model::ModelStore;

use crate::activity::GameSession;
use crate::interface::InterfaceTexts;

/// What the editor needs from the game.
#[derive(Debug, Clone, Copy)]
pub struct ContentEditorView<'a> {
    /// Everything the game knows.
    pub library: &'a ContentLibrary,
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// The game.
    pub session: &'a GameSession,
    /// Where the models go.
    pub models: &'a ModelStore,
    /// How loud each kind of sound is, or nothing when nothing is heard.
    pub levels: Option<Levels>,
    /// Width and height of the window, in pixels.
    pub window: [u32; 2],
}
