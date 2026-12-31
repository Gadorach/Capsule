use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use capsule_model::texture::TextureImage;
use wgpu::Texture;

use super::{PictureUse, SeenPicture};
use crate::queue::WorkQueue;

/// A picture that is made larger once it has been seen.
#[derive(Debug)]
pub(crate) struct WaitingPicture {
    queue: Arc<WorkQueue<SeenPicture>>,
    /// The picture as it is, until it is made larger.
    image: Mutex<Option<TextureImage>>,
    /// Where the larger picture goes.
    pub(super) texture: Texture,
    is_seen: AtomicBool,
}

impl WaitingPicture {
    pub(super) const fn new(
        queue: Arc<WorkQueue<SeenPicture>>,
        image: TextureImage,
        texture: Texture,
    ) -> Self {
        Self {
            queue,
            image: Mutex::new(Some(image)),
            texture,
            is_seen: AtomicBool::new(false),
        }
    }

    /// Asks for the larger picture the first time a surface shows this one.
    pub(crate) fn see(self: &Arc<Self>, shown: PictureUse) {
        if !self.is_seen.swap(true, Ordering::Relaxed) {
            self.queue.add(SeenPicture {
                picture: Arc::downgrade(self),
                shown,
            });
        }
    }

    /// Takes the picture as it is, which only its larger one needs.
    pub(super) fn take(&self) -> Option<TextureImage> {
        self.image.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}
