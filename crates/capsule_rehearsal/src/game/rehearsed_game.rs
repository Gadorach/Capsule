use std::error::Error;

use capsule_content::library::ContentLibrary;
use capsule_screen::input::ScreenButton;
use capsule_screen::saved::PlayerSaves;
use rhai::{Dynamic, Map};

use super::BattleGlance;

/// A game a rehearsal can play.
pub trait RehearsedGame {
    /// Everything the game knows.
    fn library(&self) -> &ContentLibrary;

    /// What the player keeps.
    fn saves(&self) -> PlayerSaves;

    /// The screen that answers the buttons.
    fn screen(&self) -> String;

    /// What its script holds.
    fn memory(&self) -> &Dynamic;

    /// The battle, if there is one.
    fn battle(&self) -> Option<BattleGlance>;

    /// Who is where in the battle, for someone who reads the log.
    fn told_battle(&self) -> String;

    /// Runs a tick with some buttons down.
    ///
    /// # Errors
    /// Fails when the game does.
    fn advance(&mut self, buttons: &[ScreenButton]) -> Result<(), Box<dyn Error + Send + Sync>>;

    /// Goes to a screen at once, whatever was there.
    ///
    /// # Errors
    /// Fails when the screen cannot be used.
    fn open(&mut self, screen: &str, arguments: Map) -> Result<(), Box<dyn Error + Send + Sync>>;
}
