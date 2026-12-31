use std::sync::Arc;

use capsule_audio::mixer::Levels;

use crate::activity::GameSession;
use crate::audio::GameSounds;
use crate::input::RumblePlayer;

/// What the player hears of a game and feels in the controllers.
#[derive(Debug)]
pub(super) struct Senses {
    /// What is heard.
    pub(super) sounds: GameSounds,
    /// What is felt.
    pub(super) rumble: RumblePlayer,
}

impl Senses {
    /// Those of a game, nothing being heard without any level.
    ///
    /// # Errors
    /// Fails when the system refuses the thread that reads the sounds.
    pub(super) fn new(
        session: &GameSession,
        levels: Option<Levels>,
        rumble: RumblePlayer,
    ) -> anyhow::Result<Self> {
        let library = Arc::clone(session.library());
        let (tick_rate, seed) = (session.tick_rate(), session.seed());
        let sounds = match levels {
            Some(levels) => GameSounds::play(library, levels, tick_rate, seed),
            None => GameSounds::unheard(library, tick_rate, seed),
        }?;
        Ok(Self { sounds, rumble })
    }

    /// Follows the tick that has just run, and tells the game what is being said.
    ///
    /// # Errors
    /// Fails when a script cannot be told.
    pub(super) fn follow(&mut self, session: &mut GameSession) -> anyhow::Result<()> {
        let orders = session.take_sounds();
        self.sounds.advance(orders, session.tick_rate())?;
        session.tell_voices(&self.sounds.voices())?;
        let orders = session.take_rumbles().into_iter();
        orders.for_each(|order| self.rumble.obey(order));
        self.rumble.advance();
        Ok(())
    }
}
