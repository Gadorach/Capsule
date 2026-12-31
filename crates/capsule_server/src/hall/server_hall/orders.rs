use std::mem;
use std::time::Duration;

use capsule_network::account::{PlayerName, PublicKey};
use capsule_network::message::SignInRefusal;
use capsule_network::service::ServerMessage;

use super::ServerHall;
use crate::hall::{Moment, OrderError};

const SECONDS_PER_MINUTE: u32 = 60;

impl ServerHall {
    /// Tells everybody that the server closes for a while in some minutes, or that it no longer does.
    ///
    /// Nothing that counts starts from then on, for no battle to be lost when it closes.
    pub fn plan_maintenance(&mut self, minutes: Option<u32>, moment: &Moment) {
        let seconds = minutes.map(|minutes| minutes.saturating_mul(SECONDS_PER_MINUTE));
        self.maintenance = seconds.map(|seconds| moment.now + Duration::from_secs(seconds.into()));
        if self.maintenance.is_some() {
            for seeker in mem::take(&mut self.seekers) {
                self.tell(seeker.player, ServerMessage::Seeking(false));
            }
        }
        let players: Vec<_> = self.sessions.keys().copied().collect();
        for player in players {
            self.tell_maintenance(player, moment);
        }
    }

    /// Tells a player when the server closes for a while.
    pub(super) fn tell_maintenance(&mut self, player: PublicKey, moment: &Moment) {
        let left = self.maintenance.map(|at| at.saturating_sub(moment.now));
        let seconds = left.map(|left| u32::try_from(left.as_secs()).unwrap_or(u32::MAX));
        self.tell(player, ServerMessage::Maintenance(seconds));
    }

    /// Forgets a player, whose name anybody can have from then on.
    ///
    /// # Errors
    /// Fails when nobody has the name, or when the players cannot be remembered.
    pub fn release(&mut self, name: &PlayerName) -> Result<(), OrderError> {
        let player = self.named(name)?;
        self.tell(player, ServerMessage::TurnedAway(SignInRefusal::UnknownAccount));
        self.leave(&player)?;
        self.ranking.forget(&player);
        if let Some(account) = self.accounts.remove(&player) {
            self.store.forget(&account)?;
        }
        Ok(())
    }

    /// Gives a prize to a player.
    ///
    /// # Errors
    /// Fails when nobody has the name, when there is no such prize, or when the players cannot be remembered.
    pub fn give(&mut self, prize: &str, name: &PlayerName) -> Result<(), OrderError> {
        let player = self.named(name)?;
        if self.given.prizes.get(prize).is_none() {
            return Err(OrderError::UnknownPrize {
                name: prize.to_owned(),
            });
        }
        Ok(self.give_prize(&player, prize.to_owned())?)
    }

    /// Takes a prize back from a player.
    ///
    /// # Errors
    /// Fails when nobody has the name, when the player does not have the prize, or when the players cannot be remembered.
    pub fn take(&mut self, prize: &str, name: &PlayerName) -> Result<(), OrderError> {
        let player = self.named(name)?;
        let mut has_it = false;
        self.change(&player, |account| has_it = account.prizes.remove(prize))?;
        if !has_it {
            return Err(OrderError::UnknownPrize {
                name: prize.to_owned(),
            });
        }
        self.tell_prizes(&player);
        Ok(())
    }

    fn named(&self, name: &PlayerName) -> Result<PublicKey, OrderError> {
        let player = self.store.named(name)?;
        player.ok_or_else(|| OrderError::UnknownPlayer { name: name.clone() })
    }
}
