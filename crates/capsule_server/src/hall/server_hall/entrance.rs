use std::time::Duration;

use capsule_network::account::PublicKey;
use capsule_network::hub::AllowanceRule;
use capsule_network::message::SignInRefusal;
use capsule_network::service::{ServerMessage, ServerSignIn, ServerWelcome};

use super::ServerHall;
use crate::hall::Moment;
use crate::hall::session::Session;
use crate::store::{StoreError, StoredAccount};

/// How often an account is made, so that nobody takes every name.
const ARRIVALS: AllowanceRule = AllowanceRule {
    most: 60,
    renewal: Duration::from_secs(10),
};

impl ServerHall {
    /// Lets a player in, whose account is made if it has to be, or tells why they cannot use it.
    ///
    /// Whoever comes twice is only there on the last computer.
    ///
    /// # Errors
    /// Fails when something cannot be remembered.
    pub fn enter(
        &mut self,
        player: PublicKey,
        sign_in: ServerSignIn,
        moment: &Moment,
    ) -> Result<Option<SignInRefusal>, StoreError> {
        if !self.accounts.contains_key(&player)
            && let Some(refusal) = self.register(player, sign_in, moment)?
        {
            return Ok(Some(refusal));
        }
        let Some(account) = self.accounts.get(&player) else {
            return Ok(Some(SignInRefusal::UnknownAccount));
        };
        let welcome = ServerWelcome {
            name: account.name.clone(),
            friends: account.friends.clone(),
            standing: self.ranking.standing(account),
            prizes: self.given.prizes.known(&account.prizes),
            gifts: self.given.gifts.all(),
            tournaments: self.tournaments_of(&player, moment),
        };
        self.seekers.retain(|seeker| seeker.player != player);
        self.sessions.insert(player, Session::default());
        self.tell(player, ServerMessage::Welcome(Box::new(welcome)));
        self.tell_contests(player, moment);
        if self.maintenance.is_some() {
            self.tell_maintenance(player, moment);
        }
        Ok(None)
    }

    /// Makes the account of a player whom the server has never seen, or tells why it cannot.
    fn register(
        &mut self,
        player: PublicKey,
        sign_in: ServerSignIn,
        moment: &Moment,
    ) -> Result<Option<SignInRefusal>, StoreError> {
        let is_named = sign_in.is_new || sign_in.is_known;
        if self.store.named(&sign_in.name)?.is_some() {
            // The key comes from the password, so that another one has not the same password.
            return Ok(Some(if is_named {
                SignInRefusal::TakenName
            } else {
                SignInRefusal::WrongPassword
            }));
        }
        if !is_named {
            return Ok(Some(SignInRefusal::UnknownAccount));
        }
        if !self.arrivals.spend(ARRIVALS, moment.now) {
            return Ok(Some(SignInRefusal::Crowded));
        }
        let account = StoredAccount::new(
            player,
            sign_in.name,
            sign_in.friends.unwrap_or_default(),
            self.settings.ranking.first,
            moment.seconds(),
        );
        self.store.keep(&[&account])?;
        self.accounts.insert(player, account);
        Ok(None)
    }

    /// Follows a player who is not there any more, who still has some time to come back to a contest.
    ///
    /// # Errors
    /// Fails when something cannot be remembered.
    pub fn leave(&mut self, player: &PublicKey) -> Result<(), StoreError> {
        self.sessions.remove(player);
        self.seekers.retain(|seeker| seeker.player != *player);
        self.leave_tournaments(player)
    }
}
