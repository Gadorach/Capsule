use std::time::Instant;

use capsule_audio::mixer::Levels;
use capsule_render::renderer::DrawTarget;
use egui::{Align2, Label, Rect, RichText, Spinner, Ui, UiBuilder, vec2};
use tracing::warn;
use wgpu::CommandEncoder;

use super::PreviewSubject;
use crate::activity::{ActivityError, GameSession, SessionPace, TickOutcome};
use crate::audio::GameSounds;
use crate::background::{Pending, Stopped};
use crate::content_editor::ContentEditorView;
use crate::drawing::{PictureArea, PictureOptions, PicturePainter};
use crate::input::ControlPorts;
use crate::report::causes;

/// Name of the thread that prepares what is shown.
const MAKER: &str = "preview";
/// Points around the reason why nothing can be shown.
const FAILURE_MARGIN: f32 = 12.0;

/// Plays, apart from the game, a screen that shows what the player changes.
#[derive(Debug, Default)]
pub struct ContentPreview {
    /// What is shown, or being prepared.
    subject: Option<PreviewSubject>,
    making: Option<Pending<Result<GameSession, ActivityError>>>,
    /// What is shown until something else is ready.
    shown: Option<ShownPreview>,
    /// Why nothing can be shown.
    failure: Option<String>,
    /// Where it is in the window, once it has been laid out.
    area: Option<PictureArea>,
    /// How loud it is, or nothing when it is not heard.
    levels: Option<Levels>,
}

/// A game that only one person looks at.
#[derive(Debug)]
struct ShownPreview {
    session: GameSession,
    pace: SessionPace,
    /// What plays its sounds, if they are heard.
    sounds: Option<GameSounds>,
}

impl ContentPreview {
    /// Whether something is being prepared.
    pub const fn is_busy(&self) -> bool {
        self.making.is_some()
    }

    /// Shows nothing any more.
    pub fn clear(&mut self) {
        *self = Self {
            levels: self.levels,
            ..Self::default()
        };
    }

    /// Changes how loud it is, nothing being heard without levels, and shows the same thing again.
    pub fn hear(&mut self, levels: Option<Levels>) {
        if self.levels != levels {
            self.levels = levels;
            self.be_quiet();
        }
    }

    /// Stops the sounds until the same thing is shown again, which is the next time it is looked at.
    pub fn be_quiet(&mut self) {
        let sounds = self.shown.as_mut().and_then(|shown| shown.sounds.take());
        if sounds.is_some() || self.levels.is_some() {
            self.subject = None;
        }
    }

    /// Whether what is shown has come to its end.
    pub fn is_over(&self) -> bool {
        self.shown.as_ref().is_some_and(|shown| shown.session.is_over())
    }

    /// Shows the same thing again from its beginning, which is already coming when something is being prepared.
    pub fn repeat(&mut self) {
        if self.making.is_none() {
            self.subject = None;
        }
    }

    /// Shows the same thing again with what the files have now, what is being prepared having read what they had.
    pub fn renew(&mut self) {
        self.making = None;
        self.subject = None;
    }

    /// Where the picture is and how it is made, `resolution` being the one of the game in hundredths.
    pub fn picture(&self, resolution: u32) -> Option<PictureOptions> {
        Some(PictureOptions {
            shape: self.shown.as_ref()?.session.shape(),
            resolution,
            area: self.area?,
        })
    }

    /// Goes on until a moment, nobody touching the controllers.
    pub fn advance(&mut self, now: Instant) {
        if let Some(made) = self.making.as_ref().and_then(Pending::poll) {
            self.making = None;
            self.receive(made, now);
        }
        let Some(ShownPreview {
            session,
            pace,
            sounds,
        }) = &mut self.shown
        else {
            return;
        };
        if session.is_over() {
            return;
        }
        let mut idle = ControlPorts::default();
        idle.plug(0);
        let outcome = pace.advance(session, now, |session| -> anyhow::Result<TickOutcome> {
            let inputs = session.inputs(&idle)?;
            session.advance(&inputs)?;
            let orders = session.take_sounds();
            if let Some(sounds) = sounds {
                sounds.advance(orders, session.tick_rate())?;
                session.tell_voices(&sounds.voices())?;
            }
            session.take_rumbles();
            Ok(TickOutcome::Run)
        });
        if let Err(error) = outcome {
            warn!("the preview cannot go on: {error:?}");
            self.failure = Some(causes(&*error));
            self.shown = None;
        }
    }

    fn receive(&mut self, made: Result<Result<GameSession, ActivityError>, Stopped>, now: Instant) {
        match made {
            Ok(Ok(session)) => {
                self.shown = Some(ShownPreview {
                    pace: SessionPace::new(&session, now),
                    sounds: self.levels.and_then(|levels| speakers(&session, levels)),
                    session,
                });
                self.failure = None;
            }
            Ok(Err(error)) => {
                warn!("the preview cannot start: {error:?}");
                self.failure = Some(causes(&error));
                self.shown = None;
            }
            Err(error) => warn!("the preview is not prepared: {error}"),
        }
    }

    /// Shows something from now on, as soon as it is ready.
    pub fn follow(&mut self, subject: PreviewSubject, view: &ContentEditorView) {
        if self.making.is_some() || self.subject.as_ref() == Some(&subject) {
            return;
        }
        match subject.first() {
            Ok(first) => {
                let library = subject.library.clone();
                let setup = view.session.apart(library, first, view.window);
                let store = view.models.clone();
                match Pending::start(MAKER, move || GameSession::new(setup, store)) {
                    Ok(making) => self.making = Some(making),
                    Err(error) => warn!("the preview is not prepared: {error}"),
                }
            }
            Err(error) => self.failure = Some(causes(&*error)),
        }
        self.subject = Some(subject);
    }

    /// Leaves room for the picture, which has the shape of a window.
    pub fn show(&mut self, ui: &mut Ui, view: &ContentEditorView) {
        let window = view.window;
        if let Some(shown) = &mut self.shown {
            shown.session.fit_window(window);
        }
        let [width, height] = match &self.shown {
            Some(shown) => shown.session.shape(),
            None => window,
        };
        let room = ui.available_rect_before_wrap();
        let shape = height as f32 / width as f32;
        let tall = (room.width() * shape).min(room.height());
        let rect = Align2::CENTER_TOP.align_size_within_rect(vec2(tall / shape, tall), room);
        ui.advance_cursor_after_rect(rect);
        let fill = ui.visuals().panel_fill;
        let around = [
            room.with_max_x(rect.min.x),
            room.with_min_x(rect.max.x),
            room.with_min_y(rect.max.y),
        ];
        for part in around {
            ui.painter().rect_filled(part, 0.0, fill);
        }
        self.area = Some(pixels(rect, ui.ctx().pixels_per_point()));
        if self.failure.is_some() || self.shown.is_none() {
            // The game that is edited is behind.
            ui.painter().rect_filled(rect, 0.0, fill);
        }
        if let Some(failure) = &self.failure {
            let inside = UiBuilder::new().max_rect(rect.shrink(FAILURE_MARGIN));
            ui.scope_builder(inside, |ui| {
                ui.colored_label(ui.visuals().error_fg_color, view.texts.interface("no_preview"));
                ui.add(Label::new(RichText::new(failure).weak().small()).wrap());
            });
        } else if self.shown.is_none() {
            ui.put(rect, Spinner::new());
        }
    }

    /// Draws the picture.
    pub fn draw(
        &self,
        painter: &mut PicturePainter,
        encoder: &mut CommandEncoder,
        target: DrawTarget,
    ) -> bool {
        let Some(shown) = &self.shown else {
            return false;
        };
        shown.session.draw(painter, encoder, target, shown.pace.share());
        true
    }
}

/// What plays the sounds of a game, or nothing when the system refuses it.
fn speakers(session: &GameSession, levels: Levels) -> Option<GameSounds> {
    let library = session.library().clone();
    let sounds = GameSounds::play(library, levels, session.tick_rate(), session.seed());
    sounds
        .inspect_err(|error| warn!("the preview is not heard: {error:?}"))
        .ok()
}

/// A part of the window in its pixels.
fn pixels(rect: Rect, scale: f32) -> PictureArea {
    let whole = |length: f32| (length * scale).round().max(0.0) as u32;
    let corner = [whole(rect.min.x), whole(rect.min.y)];
    PictureArea {
        corner,
        size: [
            whole(rect.max.x).saturating_sub(corner[0]).max(1),
            whole(rect.max.y).saturating_sub(corner[1]).max(1),
        ],
    }
}
