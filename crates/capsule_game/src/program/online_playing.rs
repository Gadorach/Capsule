use std::time::{Duration, Instant};

use capsule_render::renderer::DrawTarget;
use capsule_screen::input::PORT_COUNT;
use egui::{Align2, Color32, CornerRadius, FontId, Id, LayerId, RichText, Ui, Vec2, Window};
use wgpu::CommandEncoder;

use super::Senses;
use super::playing::Playing;
use crate::activity::{GameSession, SessionPace, TickOutcome};
use crate::drawing::PicturePainter;
use crate::input::{ControlPorts, ControlState};
use crate::interface::{InterfaceTexts, NoticePlace, show_notice_lines};
use crate::online::{RoomEnd, RoomNotice, RoomOrigin, RoomStart, SharedPlay};

/// Time what happens to the others is shown for.
const NOTICE_TIME: Duration = Duration::from_secs(6);
/// Time a computer that comes late plays again what the others have played, for each picture.
///
/// The pictures only show how far it is, which does not need many of them.
const CATCHING_UP_TIME: Duration = Duration::from_millis(90);
/// Time after which the player is told who is awaited.
const PATIENCE: Duration = Duration::from_secs(1);
const TITLE_SIZE: f32 = 22.0;
const PERCENT: f32 = 100.0;

/// A game that other computers play too.
#[derive(Debug)]
pub(super) struct OnlinePlaying {
    /// The game the player goes back to.
    kept: Box<Playing>,
    session: GameSession,
    play: SharedPlay,
    senses: Senses,
    pace: SessionPace,
    /// Whether the player is asked whether to leave, which stops nothing.
    asks_to_leave: bool,
    /// What has just happened to the others, and when.
    notices: Vec<(RoomNotice, Instant)>,
    /// When the others were awaited first, if they still are.
    awaited_since: Option<Instant>,
    /// Moment of the last picture.
    now: Instant,
}

/// What becomes of a game that other computers play too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OnlineStep {
    /// It goes on.
    GoesOn,
    /// It goes on without the other player of a battle that counts for the server.
    IsDeserted,
    /// Everybody has left it.
    IsOver,
}

impl OnlinePlaying {
    /// Starts to play with the others, the game of the player waiting for the end.
    ///
    /// # Errors
    /// Fails when the system refuses the thread that reads the sounds, which gives the game of the player back.
    pub(super) fn new(
        mut kept: Box<Playing>,
        session: GameSession,
        start: RoomStart,
        now: Instant,
    ) -> Result<Self, (Box<Playing>, anyhow::Error)> {
        let mut senses = match kept.senses_in(&session, start.game.place().index()) {
            Ok(senses) => senses,
            Err(error) => return Err((kept, error)),
        };
        if let RoomOrigin::Past { sounds, .. } = &start.origin {
            senses.sounds.take_up(sounds.clone());
            senses.sounds.catch_up(true);
        }
        let play = SharedPlay::new(start, session.tick_rate());
        kept.rest();
        Ok(Self {
            kept,
            senses,
            pace: SessionPace::new(&session, now),
            session,
            play,
            asks_to_leave: false,
            notices: Vec::new(),
            awaited_since: None,
            now,
        })
    }

    /// The game itself.
    pub(super) const fn session(&self) -> &GameSession {
        &self.session
    }

    /// Whether the question takes the keyboard and the mouse.
    pub(super) const fn has_menu(&self) -> bool {
        self.asks_to_leave
    }

    /// Tells the width and the height of the window, in pixels.
    pub(super) fn fit_window(&mut self, window: [u32; 2]) {
        self.session.fit_window(window);
        self.kept.fit_window(window);
    }

    /// The controllers that vibrate, all those of this computer being the one of the player.
    pub(super) fn shaken(&self) -> [bool; PORT_COUNT] {
        let is_shaken = self.play.progress().is_none() && self.senses.rumble.shaken().contains(&true);
        [is_shaken; PORT_COUNT]
    }

    /// Makes the game go on until a moment, or until the others have to be awaited.
    ///
    /// # Errors
    /// Fails when the game cannot go on.
    pub(super) fn advance(
        &mut self,
        now: Instant,
        controls: &ControlPorts,
        asks_menu: bool,
    ) -> Result<OnlineStep, RoomEnd> {
        self.now = now;
        self.asks_to_leave ^= asks_menu;
        let state = if self.asks_to_leave {
            ControlState::default()
        } else {
            controls.together()
        };
        self.play.follow()?;
        let told = self.play.take_notices().into_iter();
        self.notices.extend(told.map(|notice| (notice, now)));
        self.notices
            .retain(|(_, since)| now.saturating_duration_since(*since) < NOTICE_TIME);
        if self.play.progress().is_some() {
            self.catch_up(now)?;
            return Ok(OnlineStep::GoesOn);
        }
        let (play, senses) = (&mut self.play, &mut self.senses);
        let mut is_awaited = false;
        self.pace.advance(
            &mut self.session,
            now,
            |session| -> Result<TickOutcome, RoomEnd> {
                let outcome = play.run(session, state, now)?;
                is_awaited = outcome == TickOutcome::Awaited;
                if !is_awaited {
                    senses.follow(session)?;
                    play.tell_past(session, &senses.sounds);
                    play.compare(session)?;
                }
                Ok(outcome)
            },
        )?;
        self.awaited_since = is_awaited.then(|| self.awaited_since.unwrap_or(now));
        if self.session.is_over() {
            return Ok(OnlineStep::IsOver);
        }
        Ok(if self.play.is_deserted() {
            OnlineStep::IsDeserted
        } else {
            OnlineStep::GoesOn
        })
    }

    /// Plays again what the others have played, until the player plays with them.
    fn catch_up(&mut self, now: Instant) -> Result<(), RoomEnd> {
        self.pace.skip_to(now);
        let start = Instant::now();
        while start.elapsed() < CATCHING_UP_TIME && self.session.arrive()? {
            if self.play.run(&mut self.session, ControlState::default(), now)? == TickOutcome::Awaited {
                break;
            }
            self.senses.follow(&mut self.session)?;
            self.play.tell_past(&mut self.session, &self.senses.sounds);
            if self.play.progress().is_none() {
                self.senses.sounds.catch_up(false);
                break;
            }
        }
        Ok(())
    }

    /// Leaves the others and gives the game of the player back.
    pub(super) fn leave(self, controls: &ControlPorts) -> Box<Playing> {
        let mut kept = self.kept;
        kept.wake(self.now, controls);
        kept
    }

    /// Draws the game, unless it is hidden while the player catches the others up.
    pub(super) fn draw(
        &self,
        painter: &mut PicturePainter,
        encoder: &mut CommandEncoder,
        target: DrawTarget,
    ) {
        if self.play.progress().is_none() {
            self.session.draw(painter, encoder, target, self.pace.share());
        }
    }

    /// Draws what is over the game, and tells whether the player leaves.
    pub(super) fn show(&mut self, ui: &Ui, texts: &InterfaceTexts) -> bool {
        if let Some(progress) = self.play.progress() {
            show_progress(ui, texts, progress);
        }
        self.show_notices(ui, texts);
        if !self.asks_to_leave {
            return false;
        }
        let question = if self.play.is_contest() {
            "online_give_up"
        } else {
            "online_leave"
        };
        let answer = ask_to_leave(ui, texts, question);
        self.asks_to_leave = answer.is_none();
        answer.unwrap_or_default()
    }

    /// Tells what happens to the others, and who is awaited.
    fn show_notices(&self, ui: &Ui, texts: &InterfaceTexts) {
        let told = self.notices.iter().map(|(notice, _)| match notice {
            RoomNotice::Entered(name) => texts.about("online_entered", name.as_str()),
            RoomNotice::Left(name) => texts.about("online_left", name.as_str()),
            RoomNotice::Lost => texts.interface("online_lost").to_owned(),
        });
        let mut lines: Vec<_> = told.collect();
        let is_long = |since: Instant| self.now.saturating_duration_since(since) >= PATIENCE;
        if self.awaited_since.is_some_and(is_long) {
            lines.extend(
                self.play
                    .awaited()
                    .map(|name| texts.about("online_awaited", name.as_str())),
            );
        }
        show_notice_lines(ui, NoticePlace::Game, lines);
    }
}

/// Hides the game that is played again, and tells how far it is.
fn show_progress(ui: &Ui, texts: &InterfaceTexts, progress: f32) {
    let area = ui.ctx().content_rect();
    let painter = ui.ctx().layer_painter(LayerId::background());
    painter.rect_filled(area, CornerRadius::ZERO, Color32::BLACK);
    let share = format!("{:.0} %", progress * PERCENT);
    let text = texts.about("online_joining", &share);
    let font = FontId::proportional(TITLE_SIZE);
    painter.text(area.center(), Align2::CENTER_CENTER, text, font, Color32::WHITE);
}

/// Asks the player whether to leave, and gives the answer.
fn ask_to_leave(ui: &Ui, texts: &InterfaceTexts, question: &str) -> Option<bool> {
    Window::new(RichText::new(texts.interface(question)).size(TITLE_SIZE))
        .id(Id::unique("online question"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .collapsible(false)
        .resizable(false)
        .show(ui.ctx(), |ui| {
            ui.horizontal(|ui| {
                let stays = ui.button(texts.interface("resume")).clicked();
                let leaves = ui.button(texts.interface("quit")).clicked();
                (stays || leaves).then_some(leaves)
            })
            .inner
        })?
        .inner?
}
