use capsule_render::device::PictureTarget;
use capsule_render::renderer::PixelFormat;
use clap::Args;

use super::HeldControls;
use crate::drawing::{FULL_RESOLUTION, PictureArea, PictureLayout, PictureOptions};
use crate::input::ControlPorts;

/// What is played and drawn without any window.
#[derive(Debug, Clone, Args)]
pub struct OffscreenOptions {
    /// Width of the picture, in pixels.
    #[arg(long, env = "CAPSULE_CAPTURE_WIDTH", default_value_t = 1280)]
    pub width: u32,
    /// Height of the picture, in pixels.
    #[arg(long, env = "CAPSULE_CAPTURE_HEIGHT", default_value_t = 720)]
    pub height: u32,
    /// Controls to hold one after the other, such as `60 30:ahead,slowly 10:ahead,jump`, or `10:2.jump` for the second player.
    #[arg(
        long,
        env = "CAPSULE_CAPTURE_HOLD",
        value_name = "TICKS[:CONTROLS]",
        num_args = 1..,
        value_delimiter = ' ',
        default_value = "60"
    )]
    pub hold: Vec<HeldControls>,
    /// Pixels drawn along a line of the game, as a percentage of those of the picture.
    #[arg(long, env = "CAPSULE_CAPTURE_RESOLUTION", value_name = "PERCENT", default_value_t = FULL_RESOLUTION)]
    pub resolution: u32,
    /// Samples per pixel, which smooth the edges.
    #[arg(long, env = "CAPSULE_CAPTURE_SAMPLES", default_value_t = 4)]
    pub samples: u32,
}

impl OffscreenOptions {
    /// Width and height of the picture, in pixels.
    pub fn size(&self) -> [u32; 2] {
        [self.width.max(1), self.height.max(1)]
    }

    /// The pixels the game is drawn on.
    pub const fn pixels(&self) -> PixelFormat {
        PixelFormat {
            colour: PictureTarget::FORMAT,
            samples: self.samples,
        }
    }

    /// Where a game of some shape is in the picture.
    pub fn layout(&self, shape: [u32; 2]) -> PictureLayout {
        let options = PictureOptions {
            shape,
            resolution: self.resolution,
            area: PictureArea::whole(self.size()),
        };
        PictureLayout::new(options)
    }

    /// What is held and for how many ticks, one after the other.
    ///
    /// A player who has a controller at some moment has it from the beginning.
    pub fn steps(&self) -> impl Iterator<Item = (u32, ControlPorts)> {
        let mut connected = ControlPorts::default();
        for held in &self.hold {
            connected.plug_those_of(&held.ports);
        }
        self.hold.iter().map(move |held| {
            let mut ports = held.ports;
            ports.plug_those_of(&connected);
            (held.ticks, ports)
        })
    }
}
