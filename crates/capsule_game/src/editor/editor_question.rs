use capsule_content::asset::AssetReference;

use crate::screen::{AskedMusic, PictureName};

/// What the editor asks the player to choose among the files of the computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorQuestion {
    /// The picture that takes the place of another one.
    NewPicture(PictureName),
    /// Where the copy of a picture goes.
    Copy(PictureName),
    /// The folder of the pictures that take the place of those of a file.
    NewPictures(AssetReference),
    /// The folder where the copies of all the pictures of a file go.
    Copies(AssetReference),
    /// The file that is played instead of a piece of music.
    NewMusic(AskedMusic),
    /// The picture that is added to the screen.
    AddPicture,
    /// The model whose pieces are added to the screen.
    AddModel,
}
