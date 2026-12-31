use capsule_content::library::ContentLibrary;

use super::{NewContents, NewMusics, NewPictures, Retouches};

/// What the screens show and play otherwise than the disc and their scripts tell.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScreenChanges {
    /// The pieces that are not shown as the scripts tell.
    pub retouches: Retouches,
    /// The pictures that take the place of those of the scenes, besides those of the content.
    pub pictures: NewPictures,
    /// The pieces of music that are played instead of others.
    pub musics: NewMusics,
    /// What the screens have besides their scripts, for those that do not have what the content tells any more.
    pub contents: NewContents,
}

impl ScreenChanges {
    /// What the content tells.
    pub fn of(library: &ContentLibrary) -> Self {
        Self {
            retouches: Retouches::of(library),
            pictures: NewPictures::default(),
            musics: NewMusics::of(library),
            contents: NewContents::default(),
        }
    }
}
