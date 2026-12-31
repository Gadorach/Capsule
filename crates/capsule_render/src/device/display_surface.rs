use wgpu::{
    CurrentSurfaceTexture, PresentMode, Surface, SurfaceConfiguration, SurfaceTexture, TextureFormat,
};

use super::{GraphicsDevice, GraphicsError};

/// A window the graphics card draws on.
#[derive(Debug)]
pub struct DisplaySurface {
    surface: Surface<'static>,
    configuration: SurfaceConfiguration,
}

/// What the window offers for a frame.
#[derive(Debug)]
pub enum DisplayFrame {
    /// Something to draw on.
    Ready(SurfaceTexture),
    /// Nothing this time, because the window is hidden or changing.
    Skipped,
}

impl DisplaySurface {
    pub(super) fn new(
        graphics: &GraphicsDevice,
        surface: Surface<'static>,
        size: [u32; 2],
    ) -> Result<Self, GraphicsError> {
        let unsupported = || GraphicsError::UnsupportedSurface {
            adapter: graphics.adapter().get_info().name,
        };
        let [width, height] = size.map(|length| length.max(1));
        let capabilities = surface.get_capabilities(graphics.adapter());
        let mut configuration = surface
            .get_default_config(graphics.adapter(), width, height)
            .ok_or_else(unsupported)?;
        // The original computes its colours as they are displayed, without any conversion.
        configuration.format = capabilities
            .formats
            .iter()
            .copied()
            .find(|format| !format.is_srgb())
            .ok_or_else(unsupported)?;
        configuration.present_mode = present_mode(true);
        surface.configure(&graphics.device, &configuration);
        Ok(Self {
            surface,
            configuration,
        })
    }

    /// Format of the pixels.
    #[must_use]
    pub const fn format(&self) -> TextureFormat {
        self.configuration.format
    }

    /// Width and height, in pixels.
    #[must_use]
    pub const fn size(&self) -> [u32; 2] {
        [self.configuration.width, self.configuration.height]
    }

    /// Follows the size of the window.
    pub fn resize(&mut self, graphics: &GraphicsDevice, size: [u32; 2]) {
        [self.configuration.width, self.configuration.height] = size.map(|length| length.max(1));
        self.surface.configure(&graphics.device, &self.configuration);
    }

    /// Makes every picture wait for the display, or show as soon as it is ready.
    pub fn wait_for_display(&mut self, graphics: &GraphicsDevice, waits: bool) {
        let mode = present_mode(waits);
        if self.configuration.present_mode != mode {
            self.configuration.present_mode = mode;
            self.surface.configure(&graphics.device, &self.configuration);
        }
    }

    /// Asks for something to draw on.
    pub fn next_frame(&self, graphics: &GraphicsDevice) -> DisplayFrame {
        match self.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(frame) | CurrentSurfaceTexture::Suboptimal(frame) => {
                DisplayFrame::Ready(frame)
            }
            CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => {
                self.surface.configure(&graphics.device, &self.configuration);
                DisplayFrame::Skipped
            }
            CurrentSurfaceTexture::Timeout
            | CurrentSurfaceTexture::Occluded
            | CurrentSurfaceTexture::Validation => DisplayFrame::Skipped,
        }
    }
}

const fn present_mode(waits_for_display: bool) -> PresentMode {
    if waits_for_display {
        // Every surface has this mode, and it never shows two halves of different pictures.
        PresentMode::Fifo
    } else {
        PresentMode::AutoNoVsync
    }
}
