use std::sync::Arc;

use capsule_model::texture::TextureImage;
use wgpu::{TextureView, TextureViewDescriptor};

use super::{store_texture, store_texture_with_room};
use crate::device::GraphicsDevice;
use crate::enlargement::{ENLARGEMENT, PictureEnlarger, PictureUse, WaitingPicture};

/// Largest width and height of a picture whose edges can be made finer.
const PLAIN: u32 = 1;

/// A picture of a model, stored in the graphics card.
#[derive(Debug, Clone)]
pub(crate) struct StoredPicture {
    pub(crate) view: TextureView,
    /// What makes it larger once it has been seen, if something does.
    waiting: Option<Arc<WaitingPicture>>,
}

impl StoredPicture {
    /// Stores a picture, which an enlarger makes larger once it has been seen if there is one.
    pub(super) fn new(
        graphics: &GraphicsDevice,
        image: &TextureImage,
        enlarger: Option<&PictureEnlarger>,
    ) -> Self {
        let most = graphics.device.limits().max_texture_dimension_2d;
        let longest = image.width.max(image.height);
        // A picture that a mod gives with more pixels than the one of the disc is fine enough.
        let is_suitable = longest > PLAIN && longest * ENLARGEMENT <= most && !image.is_finer();
        let enlarger = enlarger.filter(|_| is_suitable);
        let texture = if enlarger.is_some() {
            store_texture_with_room(graphics, image)
        } else {
            store_texture(graphics, image)
        };
        Self {
            view: texture.create_view(&TextureViewDescriptor::default()),
            waiting: enlarger.map(|enlarger| enlarger.wait_for(image, texture)),
        }
    }

    /// Tells that a surface shows it.
    pub(crate) fn see(&self, shown: PictureUse) {
        if let Some(waiting) = &self.waiting {
            waiting.see(shown);
        }
    }
}
