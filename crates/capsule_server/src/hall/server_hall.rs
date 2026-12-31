use std::collections::BTreeMap;
use std::mem;
use std::sync::Arc;
use std::time::Duration;

use capsule_network::account::{PlayerName, PublicKey};
use capsule_network::hub::{Allowance, AllowanceRule};
use capsule_network::service::{
    ContestNumber, PlayerRequest, PrizeRequest, RankedPlayer, ServerMessage, TournamentName,
};

use super::Moment;
use super::guest_list::GuestList;
use super::ranking_table::RankingTable;
use super::seeker::Seeker;
use super::session::Session;
use crate::contest::RunningContest;
use crate::prize::GivenMods;
use crate::settings::{ServerSettings, TournamentPlan};
use crate::store::{ServerStore, StoreError, StoredAccount};
use crate::tournament::RunningTournament;

mod contests;
mod entrance;
mod orders;
mod tournaments;

#[cfg(test)]
mod tests;

/// How often a player asks something.
const TALK: AllowanceRule = AllowanceRule {
    most: 60,
    renewal: Duration::from_millis(500),
};

/// What the server knows of the players, does for them and tells them.
#[derive(Debug)]
pub struct ServerHall {
    settings: ServerSettings,
    store: ServerStore,
    given: GivenMods,
    /// Everybody who has an account.
    accounts: BTreeMap<PublicKey, StoredAccount>,
    ranking: RankingTable,
    /// The players who are there.
    sessions: BTreeMap<PublicKey, Session>,
    /// How many accounts can still be made.
    arrivals: Allowance,
    /// Those who look for somebody, the first one to come coming first.
    seekers: Vec<Seeker>,
    /// The contests that are not over.
    contests: BTreeMap<ContestNumber, RunningContest>,
    tournaments: BTreeMap<TournamentName, RunningTournament>,
    /// Whether the players have not been told what the tournaments are.
    are_tournaments_new: bool,
    /// When the server closes for a while, if it does.
    maintenance: Option<Duration>,
    letters: Vec<(PublicKey, ServerMessage)>,
}

impl ServerHall {
    /// Opens again with everything that the server remembers.
    ///
    /// # Errors
    /// Fails when it cannot be read.
    pub fn open(
        settings: ServerSettings,
        store: ServerStore,
        given: GivenMods,
        plans: BTreeMap<TournamentName, TournamentPlan>,
        moment: &Moment,
    ) -> Result<Self, StoreError> {
        let mut ranking = RankingTable::default();
        let mut accounts = BTreeMap::new();
        for account in store.accounts()? {
            ranking.place(&account);
            accounts.insert(account.key, account);
        }
        let mut tournaments = BTreeMap::new();
        for (name, plan) in plans {
            let stored = store.tournament(&name)?.unwrap_or_default();
            tournaments.insert(name, RunningTournament::new(plan, stored, moment));
        }
        Ok(Self {
            settings,
            store,
            given,
            accounts,
            ranking,
            sessions: BTreeMap::new(),
            arrivals: Allowance::default(),
            seekers: Vec::new(),
            contests: BTreeMap::new(),
            tournaments,
            are_tournaments_new: false,
            maintenance: None,
            letters: Vec::new(),
        })
    }

    /// How many players have an account.
    #[must_use]
    pub fn account_count(&self) -> usize {
        self.accounts.len()
    }

    /// The name of a player who has an account.
    #[must_use]
    pub fn account_name(&self, player: &PublicKey) -> Option<&PlayerName> {
        self.accounts.get(player).map(|account| &account.name)
    }

    /// The names of the players who are there.
    pub fn present(&self) -> impl Iterator<Item = &PlayerName> {
        let accounts = self
            .sessions
            .keys()
            .filter_map(|player| self.accounts.get(player));
        accounts.map(|account| &account.name)
    }

    /// Does what a player who is there asks, and tells whether they can stay.
    ///
    /// # Errors
    /// Fails when something cannot be remembered.
    pub fn hear(
        &mut self,
        player: PublicKey,
        request: PlayerRequest,
        moment: &Moment,
    ) -> Result<bool, StoreError> {
        let Some(session) = self.sessions.get_mut(&player) else {
            return Ok(false);
        };
        if !session.talk.spend(TALK, moment.now) {
            return Ok(false);
        }
        match request {
            PlayerRequest::SignIn(_) => return Ok(false),
            PlayerRequest::Find(name) => {
                let key = self.store.named(&name)?;
                self.tell(player, ServerMessage::Found { name, key });
            }
            PlayerRequest::KeepFriends(friends) => {
                self.change(&player, |account| account.friends = friends)?
            }
            PlayerRequest::Seek(fingerprint) => self.seek(player, *fingerprint, moment)?,
            PlayerRequest::StopSeeking => {
                self.seekers.retain(|seeker| seeker.player != player);
                self.tell(player, ServerMessage::Seeking(false));
            }
            PlayerRequest::Enter { name, fingerprint } => {
                self.enter_tournament(player, &name, *fingerprint)?
            }
            PlayerRequest::Withdraw(name) => self.withdraw(&player, &name)?,
            PlayerRequest::Come(number) => self.come(&player, number),
            PlayerRequest::Start(number) => self.start(&player, number, moment),
            PlayerRequest::Report { number, report } => self.take_report(player, number, report, moment)?,
            PlayerRequest::Rank => self.tell_ranking(player),
            PlayerRequest::Lend(borrowers) => session.borrowers = borrowers.into_iter().collect(),
        }
        Ok(true)
    }

    /// Does what the moment asks for.
    ///
    /// # Errors
    /// Fails when something cannot be remembered.
    pub fn follow_time(&mut self, moment: &Moment) -> Result<(), StoreError> {
        self.end_contests(moment)?;
        // The next matches wait until the server is there again, since it does not remember those that are played.
        if self.maintenance.is_none() {
            self.follow_tournaments(moment)?;
        }
        if mem::take(&mut self.are_tournaments_new) {
            let players: Vec<_> = self.sessions.keys().copied().collect();
            for player in players {
                let tournaments = self.tournaments_of(&player, moment);
                self.tell(player, ServerMessage::Tournaments(tournaments));
            }
        }
        Ok(())
    }

    /// Takes everything that the players have to be told.
    pub fn take_letters(&mut self) -> Vec<(PublicKey, ServerMessage)> {
        mem::take(&mut self.letters)
    }

    /// The files of a prize for the player who has won it or for those who play with them, or what everybody who is there can have.
    #[must_use]
    pub fn prize(&self, player: &PublicKey, request: &PrizeRequest) -> Option<Arc<[u8]>> {
        let Some(owner) = &request.owner else {
            self.sessions.get(player)?;
            let (_, files) = self.given.gifts.find(&request.digest)?;
            return Some(Arc::clone(files));
        };
        let session = self.sessions.get(owner)?;
        if owner != player && !session.borrowers.contains(player) {
            return None;
        }
        let (name, files) = self.given.prizes.find(&request.digest)?;
        let account = self.accounts.get(owner)?;
        account.prizes.contains(name).then(|| Arc::clone(files))
    }

    fn guests(&self) -> GuestList<'_> {
        GuestList {
            accounts: &self.accounts,
            sessions: &self.sessions,
            contests: &self.contests,
        }
    }

    /// Tells something to a player, which nobody hears when they are not there.
    fn tell(&mut self, player: PublicKey, message: ServerMessage) {
        if self.sessions.contains_key(&player) {
            self.letters.push((player, message));
        }
    }

    /// Changes something of a player, which is remembered.
    fn change(
        &mut self,
        player: &PublicKey,
        change: impl FnOnce(&mut StoredAccount),
    ) -> Result<(), StoreError> {
        let Some(account) = self.accounts.get_mut(player) else {
            return Ok(());
        };
        change(account);
        self.store.keep(&[&*account])
    }

    fn tell_ranking(&mut self, player: PublicKey) {
        let best = self.ranking.best(self.settings.ranking.shown);
        let best = best.filter_map(|key| self.accounts.get(key));
        let players = best.map(|account| RankedPlayer {
            name: account.name.clone(),
            standing: self.ranking.standing(account),
        });
        let players = players.collect();
        if let Some(account) = self.accounts.get(&player) {
            let own = self.ranking.standing(account);
            self.tell(player, ServerMessage::Ranking { players, own });
        }
    }
}
