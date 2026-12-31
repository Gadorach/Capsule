use std::io;
use std::sync::Arc;
use std::time::Instant;

use capsule_content::definition::common::DefinitionId;
use capsule_render::model::ModelStore;
use capsule_render::renderer::DrawTarget;
use capsule_screen::input::ScreenButton;
use rhai::{INT, Map};
use wgpu::CommandEncoder;

use crate::activity::{ActivityError, FirstActivity, GameSession, SessionPace, TickOutcome};
use crate::background::Pending;
use crate::drawing::PicturePainter;
use crate::input::ControlPorts;

/// Name of the thread that makes the room.
const MAKER: &str = "room";

/// A room of the game that is behind the pages, which nothing the player does reaches and which is not heard.
#[derive(Debug)]
pub struct LauncherRoom {
    session: GameSession,
    pace: SessionPace,
    /// Ticks since the first room, which the ones that replace it go on from.
    ticks: INT,
    /// Ticks since the room was asked to leave, if it was.
    departure: Option<u32>,
}

/// Name of the ticks among what the screen is given.
const TICKS: &str = "ticks";

impl LauncherRoom {
    /// Starts to make a screen with the content of a game, in another thread.
    ///
    /// Nothing the player keeps is changed by it. `ticks` are those that have passed since the first room.
    ///
    /// # Errors
    /// Fails when the system refuses the thread.
    pub fn make(
        game: &GameSession,
        screen: &DefinitionId,
        store: ModelStore,
        window: [u32; 2],
        ticks: INT,
    ) -> io::Result<Pending<Result<GameSession, ActivityError>>> {
        let first = FirstActivity::Screen {
            screen: screen.clone(),
            arguments: Map::from_iter([(TICKS.into(), ticks.into())]),
        };
        let setup = game.apart(Arc::clone(game.library()), first, window);
        Pending::start(MAKER, move || GameSession::new(setup, store))
    }

    /// Shows a screen from now on, which was made at some ticks.
    pub fn new(session: GameSession, now: Instant, ticks: INT) -> Self {
        Self {
            pace: SessionPace::new(&session, now),
            ticks,
            departure: None,
            session,
        }
    }

    /// Makes it go on until a moment.
    ///
    /// # Errors
    /// Fails when its screen cannot go on.
    pub fn advance(&mut self, now: Instant) -> Result<(), ActivityError> {
        let (departure, passed) = (&mut self.departure, &mut self.ticks);
        self.pace.advance(&mut self.session, now, |session| {
            let mut controls = ControlPorts::default();
            // The room leaves with the button that starts a game, as the player had it down for one tick.
            if *departure == Some(0)
                && let Some(first) = controls.plug(0)
            {
                first.buttons.extend([ScreenButton::Start]);
            }
            if let Some(ticks) = departure {
                *ticks += 1;
            }
            run_tick(session, &controls)?;
            *passed += 1;
            Ok(TickOutcome::Run)
        })
    }

    /// Makes it go on until the ticks that the room it replaces has reached.
    ///
    /// # Errors
    /// Fails when its screen cannot go on.
    pub fn catch_up(&mut self, ticks: INT) -> Result<(), ActivityError> {
        while self.ticks < ticks && self.session.arrive()? {
            run_tick(&mut self.session, &ControlPorts::default())?;
            self.ticks += 1;
        }
        Ok(())
    }

    /// Ticks since the first room.
    pub const fn ticks(&self) -> INT {
        self.ticks
    }

    /// Asks it to leave, once.
    pub fn leave(&mut self) {
        self.departure.get_or_insert(0);
    }

    /// Ticks since it was asked to leave, with the part of the next one that has passed.
    pub fn departed(&self) -> Option<f32> {
        self.departure.map(|ticks| ticks as f32 + self.pace.share())
    }

    /// Tells the width and the height of the window, in pixels.
    pub fn fit_window(&mut self, window: [u32; 2]) {
        self.session.fit_window(window);
    }

    /// Width and height of the shape of its picture.
    pub fn shape(&self) -> [u32; 2] {
        self.session.shape()
    }

    /// Waits until the pictures of its models are as large as they can be.
    pub fn finish_pictures(&self) {
        self.session.finish_pictures();
    }

    /// Draws it.
    pub fn draw(&self, painter: &mut PicturePainter, encoder: &mut CommandEncoder, target: DrawTarget) {
        self.session.draw(painter, encoder, target, self.pace.share());
    }
}

/// Runs a tick that nobody hears.
fn run_tick(session: &mut GameSession, controls: &ControlPorts) -> Result<(), ActivityError> {
    let inputs = session.inputs(controls)?;
    session.advance(&inputs)?;
    session.take_sounds();
    session.take_rumbles();
    Ok(())
}
