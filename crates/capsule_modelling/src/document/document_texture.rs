use capsule_model::texture::TextureImage;

/// An image of a model.
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentTexture {
    /// Its name, if it has any.
    pub name: Option<String>,
    /// Its pixels.
    pub image: TextureImage,
}
