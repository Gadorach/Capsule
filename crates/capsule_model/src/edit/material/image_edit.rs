use crate::texture::TextureImage;

/// What the player has given an image of the model.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImageEdit {
    /// Its name, if it has any.
    pub name: Option<String>,
    /// The picture that takes its place, if any does.
    pub picture: Option<TextureImage>,
}

impl ImageEdit {
    /// Whether it changes nothing.
    #[must_use]
    pub const fn is_none(&self) -> bool {
        self.name.is_none() && self.picture.is_none()
    }
}
