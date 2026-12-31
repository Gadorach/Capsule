//! A game whose pictures are looked at one after another.

use std::cell::RefCell;
use std::error::Error;
use std::rc::Rc;

use capsule_content::library::ContentLibrary;
use capsule_rehearsal::game::{BattleGlance, RehearsedGame};
use capsule_render::device::PictureTarget;
use capsule_screen::input::ScreenButton;
use capsule_screen::saved::PlayerSaves;
use rhai::{Dynamic, Map};

use super::played_session::PlayedSession;

/// Shares of a tick at which a picture is drawn.
const SHARES: [f32; 2] = [0.0, 0.5];
/// Most pictures a flash lasts.
const LONGEST_FLASH: usize = 6;
/// Least change of the brightness from a picture to the next one where a flash starts or ends, and where a hole does.
const FLASH: f32 = 0.02;
const HOLE: f32 = 0.1;
/// How much steeper than the changes beside it such a change is, which a fade never is.
const STEEPER: f32 = 2.0;
/// Changes that are looked at beside it, as some things only move from a tick to the next one.
const BESIDE: usize = 2;
/// Most pictures the card keeps before they are read, which is quicker for many of them at once.
const MOST_UNREAD: usize = 64;

/// A picture that has been seen.
struct SeenPicture {
    screen: String,
    brightness: f32,
}

/// A game and the brightness of the pictures that follow each other.
pub struct WatchedGame {
    pub game: PlayedSession,
    /// The pictures that are not read yet, with their screens.
    unread: Vec<(String, PictureTarget)>,
    pictures: Vec<SeenPicture>,
    flashes: Rc<RefCell<Vec<String>>>,
}

impl WatchedGame {
    pub fn new(game: PlayedSession) -> Self {
        Self {
            game,
            unread: Vec::new(),
            pictures: Vec::new(),
            flashes: Rc::default(),
        }
    }

    /// The flashes that are found from now on.
    pub fn flashes(&self) -> Rc<RefCell<Vec<String>>> {
        Rc::clone(&self.flashes)
    }

    /// Looks at the pictures of the last tick.
    pub fn watch(&mut self) {
        let screen = self.game.screen();
        for share in SHARES {
            let picture = self.game.draw(share);
            self.unread.push((screen.clone(), picture));
        }
        if self.unread.len() >= MOST_UNREAD {
            self.read();
        }
    }

    fn read(&mut self) {
        let game = &self.game;
        let pictures = self.unread.drain(..);
        self.pictures
            .extend(pictures.map(|(screen, picture)| SeenPicture {
                screen,
                brightness: game.brightness(&picture),
            }));
    }

    /// Runs some ticks without any button, looking at their pictures.
    pub fn wait(&mut self, ticks: usize) {
        for _ in 0..ticks {
            self.advance(&[]).expect("a game that goes on");
        }
    }

    /// Notes the few pictures that come and go at once between darker ones, or between brighter ones, then forgets all
    /// of them.
    pub fn check(&mut self) {
        self.read();
        for first in 1..self.pictures.len() {
            let flash = (1..=LONGEST_FLASH).find_map(|length| self.flash(first, length));
            self.flashes.borrow_mut().extend(flash);
        }
        self.pictures.clear();
    }

    /// The flash of that many pictures that starts there, if there is one.
    fn flash(&self, first: usize, length: usize) -> Option<String> {
        let next = first + length;
        let (comes, goes) = (self.change(first)?, self.change(next)?);
        let before = (1..=BESIDE).filter_map(|far| self.change(first.checked_sub(far)?));
        let after = (1..=BESIDE).filter_map(|far| self.change(next + far));
        let least = if comes > 0.0 { FLASH } else { HOLE };
        let is_flash = comes * goes < 0.0 && is_abrupt(comes, before, least) && is_abrupt(goes, after, least);
        is_flash.then(|| {
            let [before, seen, after] = [first - 1, first, next].map(|picture| &self.pictures[picture]);
            format!(
                "{} at the picture {first}, {length} long: {}, {} then {} in {}",
                seen.screen, before.brightness, seen.brightness, after.brightness, after.screen
            )
        })
    }

    /// What the brightness gains from the picture before to that one.
    fn change(&self, picture: usize) -> Option<f32> {
        let before = self.pictures.get(picture.checked_sub(1)?)?;
        Some(self.pictures.get(picture)?.brightness - before.brightness)
    }
}

/// Whether the brightness jumps, compared with its changes beside.
fn is_abrupt(change: f32, beside: impl Iterator<Item = f32>, least: f32) -> bool {
    change.abs() > least + STEEPER * beside.map(f32::abs).fold(0.0, f32::max)
}

impl RehearsedGame for WatchedGame {
    fn library(&self) -> &ContentLibrary {
        self.game.library()
    }

    fn saves(&self) -> PlayerSaves {
        self.game.saves()
    }

    fn screen(&self) -> String {
        self.game.screen()
    }

    fn memory(&self) -> &Dynamic {
        self.game.memory()
    }

    fn battle(&self) -> Option<BattleGlance> {
        self.game.battle()
    }

    fn told_battle(&self) -> String {
        self.game.told_battle()
    }

    /// The blows of a battle that goes on flash, and are not looked at.
    fn advance(&mut self, buttons: &[ScreenButton]) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.game.advance(buttons)?;
        if self.battle().is_some_and(|battle| battle.is_running) {
            self.check();
        } else {
            self.watch();
        }
        Ok(())
    }

    fn open(&mut self, screen: &str, arguments: Map) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.game.open(screen, arguments)
    }
}
