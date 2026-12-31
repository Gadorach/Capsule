//! The graphics card of the tests, which draws without any window.

use std::sync::{Mutex, PoisonError};

use capsule_render::device::{GraphicsDevice, GraphicsError, PictureTarget};
use capsule_render::renderer::{DrawTarget, PixelFormat};
use wgpu::PollType;

use crate::activity::GameSession;
use crate::drawing::PicturePainter;

/// The card that all the tests of a program share, as some drivers refuse now and then to start it several times at once.
static GRAPHICS: Mutex<Option<GraphicsDevice>> = Mutex::new(None);

/// The card itself.
pub fn graphics() -> Result<GraphicsDevice, GraphicsError> {
    let mut shared = GRAPHICS.lock().unwrap_or_else(PoisonError::into_inner);
    let graphics = match &*shared {
        Some(graphics) => graphics.clone(),
        None => shared.insert(pollster::block_on(GraphicsDevice::new())?).clone(),
    };
    Ok(graphics)
}

/// A painter of its own for a test, on the card that they share.
pub fn painter() -> Result<PicturePainter, GraphicsError> {
    let format = PixelFormat {
        colour: PictureTarget::FORMAT,
        samples: 1,
    };
    Ok(PicturePainter::new(graphics()?, format))
}

/// A picture of a game between its last two ticks.
pub fn drawn(
    session: &GameSession,
    painter: &mut PicturePainter,
    size: [u32; 2],
    share: f32,
) -> PictureTarget {
    let graphics = painter.graphics.clone();
    let picture = PictureTarget::new(&graphics, size);
    let pixels = picture.view();
    let target = DrawTarget::new(&pixels, size);
    let mut encoder = graphics.device.create_command_encoder(&Default::default());
    session.draw(painter, &mut encoder, target, share);
    graphics.queue.submit([encoder.finish()]);
    // The card gives back the memory of a picture once it is drawn and somebody asks.
    graphics.device.poll(PollType::Poll).expect("a card that draws");
    picture
}
