use std::iter;
use std::thread;
use std::time::{Duration, Instant};

use capsule_render::device::{GraphicsDevice, PictureTarget};
use capsule_render::renderer::DrawTarget;
use clap::Args;
use wgpu::{CommandEncoderDescriptor, PollType};

use super::offscreen_options::OffscreenOptions;
use super::{ContentOptions, StartOptions};
use crate::activity::{GameSession, SessionPace, TickOutcome};
use crate::drawing::{GamePicture, PicturePainter};
use crate::settings::PlayerSettings;
use crate::timing::{PictureClock, PictureMeter, PictureTimes};

/// Play without any window, as if on a display, and measure how long the pictures take.
#[derive(Debug, Clone, Args)]
pub struct MeasureCommand {
    /// Pictures the display shows in a second.
    #[arg(long, env = "CAPSULE_MEASURE_RATE", default_value_t = 144, value_parser = clap::value_parser!(u32).range(1..))]
    pub rate: u32,
    /// What is played and drawn.
    #[command(flatten)]
    pub offscreen: OffscreenOptions,
}

impl MeasureCommand {
    /// Plays at the speed of the game and writes the times in the log.
    ///
    /// # Errors
    /// Fails when the content or the graphics card cannot be used.
    pub fn run(&self, content: &ContentOptions, start: &StartOptions) -> anyhow::Result<()> {
        let folder = content.user_folder()?;
        let settings = PlayerSettings::read(&folder.settings())?;
        let library = content.library(&settings)?;
        let mut setup = start.session(library, &settings.battle)?;
        setup.saved = folder.saves().read(settings.save)?;
        setup.seed = start.seed.unwrap_or_default();
        setup.window = self.offscreen.size();

        let graphics = pollster::block_on(GraphicsDevice::new())?;
        let mut painter = PicturePainter::new(graphics, self.offscreen.pixels());
        let mut session = GameSession::new(setup, painter.scenes.models().clone())?;
        let picture = PictureTarget::new(&painter.graphics, self.offscreen.size());
        let pixels = picture.view();
        let target = DrawTarget::new(&pixels, self.offscreen.size());

        let mut game = GamePicture::default();
        let interval = Duration::from_secs(1) / self.rate;
        let mut held = self
            .offscreen
            .steps()
            .flat_map(|(ticks, controls)| iter::repeat_n(controls, ticks as usize));
        let mut meter = PictureMeter::default();
        let mut shown = Instant::now();
        let mut clock = PictureClock::new(Some(interval), shown);
        let mut pace = SessionPace::new(&session, shown);
        let mut moment = shown;
        let mut is_over = false;
        while !is_over {
            let begun = Instant::now();
            let last_moment = std::mem::replace(&mut moment, clock.next(begun));
            pace.advance(&mut session, moment, |session| -> anyhow::Result<TickOutcome> {
                match held.next() {
                    Some(controls) => {
                        let inputs = session.inputs(&controls)?;
                        session.advance(&inputs)?;
                    }
                    None => is_over = true,
                }
                session.take_sounds();
                Ok(TickOutcome::Run)
            })?;
            let ticks = begun.elapsed();
            let mut encoder = painter
                .graphics
                .device
                .create_command_encoder(&CommandEncoderDescriptor::default());
            let share = pace.share();
            let layout = self.offscreen.layout(session.shape());
            game.draw(
                &mut painter,
                &mut encoder,
                target,
                &layout,
                |painter, encoder, target| {
                    session.draw(painter, encoder, target, share);
                },
            );
            painter.graphics.queue.submit([encoder.finish()]);
            let drawing = begun.elapsed() - ticks;
            painter.graphics.device.poll(PollType::wait_indefinitely())?;

            // The display shows the picture at the first of its regular moments once it is ready.
            let whole = begun.elapsed();
            let last_shown = shown;
            while shown < begun + whole {
                shown += interval;
            }
            thread::sleep(shown.saturating_duration_since(Instant::now()));
            let since_last = shown - last_shown;
            let times = PictureTimes {
                interval: since_last,
                uneven: since_last.abs_diff(moment - last_moment),
                whole,
                ticks,
                drawing,
            };
            meter.record(times, Some(interval));
        }
        painter.graphics.check()?;
        meter.report();
        Ok(())
    }
}
