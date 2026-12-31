use capsule_content::definition::battle::BattlePlan;
use capsule_screen::input::PortNames;
use capsule_screen::player::ScreenOpening;
use capsule_screen::saved::{SaveSlot, SavedData};

use super::GameSession;
use crate::activity::{ActivityError, SessionPast};

impl GameSession {
    /// Those who play from other computers, whom every copy knows.
    pub(super) fn names(&self) -> PortNames {
        let shared = self.shared.as_ref();
        shared.map(|shared| shared.names.clone()).unwrap_or_default()
    }

    /// Remembers the game as it is before a screen opens, when those who come late need it and nothing waits under the screen.
    pub(super) fn tell_past(&mut self, opening: &ScreenOpening, battle: Option<&BattlePlan>) {
        let is_told = self.shared.as_ref().is_some_and(|shared| shared.tells_past);
        if is_told && self.waiting.is_empty() && self.is_played() {
            let past = SessionPast::before(opening, battle, self.music.clone());
            self.past = Some(Box::new(past));
        }
    }

    /// Takes where those who come late go on from, if it has changed since the last call.
    pub const fn take_past(&mut self) -> Option<Box<SessionPast>> {
        self.past.take()
    }

    /// Lets somebody come into a shared game with what they have brought, which has to be done before the same tick everywhere.
    ///
    /// # Errors
    /// Fails when what is being loaded cannot be used.
    pub fn enter(&mut self, port: usize, name: String, saved: &SavedData) -> Result<(), ActivityError> {
        // The screen that opens only sees who was there before.
        self.settle()?;
        self.names().give(port, name);
        let slot = self.saved.slots().nth(port);
        if let Some(slot) = slot.filter(|slot| *slot != SaveSlot::Player) {
            self.saved.slot(slot).replace(saved);
        }
        Ok(())
    }
}
