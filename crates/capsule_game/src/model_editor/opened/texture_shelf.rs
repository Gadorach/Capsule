use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_model::texture::TextureWrap;
use capsule_modelling::document::DocumentTexture;
use egui::{ColorImage, Context, TextureHandle, TextureOptions, TextureWrapMode};

const BYTES_PER_PIXEL: usize = 4;

/// An image of the model, as the interface shows it.
#[derive(Clone)]
struct ShelvedImage {
    /// The image it was made from.
    source: Arc<DocumentTexture>,
    handle: TextureHandle,
}

/// The images of the model that the interface has shown.
#[derive(Clone, Default)]
pub struct TextureShelf {
    /// The images, by their positions and by what they show outside their edges.
    images: BTreeMap<(usize, u8), ShelvedImage>,
}

impl TextureShelf {
    /// The image at a position of the model, stored again once it has changed.
    pub fn get(
        &mut self,
        context: &Context,
        position: usize,
        texture: &Arc<DocumentTexture>,
    ) -> &TextureHandle {
        self.get_wrapped(context, position, texture, TextureWrap::Clamp)
    }

    /// The same image, which shows what a surface does outside its edges.
    pub fn get_wrapped(
        &mut self,
        context: &Context,
        position: usize,
        texture: &Arc<DocumentTexture>,
        wrap: TextureWrap,
    ) -> &TextureHandle {
        let (kind, wrap_mode) = match wrap {
            TextureWrap::Clamp => (0, TextureWrapMode::ClampToEdge),
            TextureWrap::Repeat => (1, TextureWrapMode::Repeat),
            TextureWrap::Mirror => (2, TextureWrapMode::MirroredRepeat),
        };
        let key = (position, kind);
        let is_known = self
            .images
            .get(&key)
            .is_some_and(|image| Arc::ptr_eq(&image.source, texture));
        if !is_known {
            let image = &texture.image;
            let size = [image.width, image.height].map(|length| length as usize);
            let is_whole = image.pixels.len() == size[0] * size[1] * BYTES_PER_PIXEL;
            let picture = if is_whole {
                ColorImage::from_rgba_unmultiplied(size, &image.pixels)
            } else {
                ColorImage::example()
            };
            let options = TextureOptions {
                wrap_mode,
                ..TextureOptions::LINEAR
            };
            let shelved = ShelvedImage {
                source: Arc::clone(texture),
                handle: context.load_texture(format!("model image {position}"), picture, options),
            };
            self.images.insert(key, shelved);
        }
        &self.images[&key].handle
    }
}

impl std::fmt::Debug for TextureShelf {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_list().entries(self.images.keys()).finish()
    }
}
