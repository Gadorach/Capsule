use capsule_content::definition::contents::LayerPlace;
use capsule_content::library::ContentLibrary;

use crate::editor::PictureShelf;
use crate::screen::SpaceScreen;

/// What is around a piece of the contents.
#[derive(Debug)]
pub struct PieceSurroundings<'a> {
    /// The layers of the screen.
    pub layers: &'a [LayerPlace],
    /// Everything the game knows.
    pub library: &'a ContentLibrary,
    /// The files that have been read.
    pub shelf: &'a mut PictureShelf,
    /// Whether the script lets the player choose among the contents.
    pub follows_choices: bool,
    /// Where everything is.
    pub world: &'a SpaceScreen,
}
