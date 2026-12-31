use capsule_network::account::PublicKey;
use capsule_network::fingerprint::Fingerprint;
use capsule_network::service::{
    ContestKind, ContestNumber, ServerMessage, ServerRefusal, TournamentName, TournamentState,
};

use super::ServerHall;
use crate::contest::Judgement;
use crate::hall::Moment;
use crate::hall::guest_list::GuestList;
use crate::store::StoreError;
use crate::tournament::{KnownPlayers as _, TournamentOrder};

impl ServerHall {
    /// Lets a player in a tournament, or tells them why they cannot be.
    pub(super) fn enter_tournament(
        &mut self,
        player: PublicKey,
        name: &TournamentName,
        fingerprint: Fingerprint,
    ) -> Result<(), StoreError> {
        let entered = match self.tournaments.get_mut(name) {
            Some(tournament) => tournament.enter(player, fingerprint),
            None => Err(ServerRefusal::UnknownTournament),
        };
        match entered {
            Ok(true) => self.keep_tournament(name),
            Ok(false) => Ok(()),
            Err(refusal) => {
                self.tell(player, ServerMessage::Refused(refusal));
                Ok(())
            }
        }
    }

    /// Lets a player out of a tournament that has not started.
    pub(super) fn withdraw(&mut self, player: &PublicKey, name: &TournamentName) -> Result<(), StoreError> {
        let tournament = self.tournaments.get_mut(name);
        if tournament.is_some_and(|tournament| tournament.withdraw(player)) {
            self.keep_tournament(name)?;
        }
        Ok(())
    }

    /// Lets a player who is not there any more out of the tournaments that need everybody.
    pub(super) fn leave_tournaments(&mut self, player: &PublicKey) -> Result<(), StoreError> {
        let changed = self
            .tournaments
            .iter_mut()
            .filter_map(|(name, tournament)| tournament.lose(player).then(|| name.clone()));
        let changed: Vec<_> = changed.collect();
        changed.iter().try_for_each(|name| self.keep_tournament(name))
    }

    /// Goes on with the tournament that a contest is a match of.
    pub(super) fn settle_match(
        &mut self,
        name: &TournamentName,
        number: ContestNumber,
        judgement: Judgement,
        points: [i32; 2],
    ) -> Result<(), StoreError> {
        let tournament = self.tournaments.get_mut(name);
        if tournament.is_some_and(|tournament| tournament.settle(number, judgement, points)) {
            self.keep_tournament(name)?;
        }
        Ok(())
    }

    /// Does what the moment asks for in every tournament.
    pub(super) fn follow_tournaments(&mut self, moment: &Moment) -> Result<(), StoreError> {
        let guests = GuestList {
            accounts: &self.accounts,
            sessions: &self.sessions,
            contests: &self.contests,
        };
        let patience = self.settings.patience;
        let changed = self.tournaments.iter_mut().filter_map(|(name, tournament)| {
            let orders = tournament.follow(moment, patience, &guests)?;
            Some((name.clone(), orders))
        });
        let changed: Vec<_> = changed.collect();
        for (name, orders) in changed {
            for order in orders {
                self.obey(&name, order, moment)?;
            }
            self.keep_tournament(&name)?;
        }
        Ok(())
    }

    fn obey(
        &mut self,
        name: &TournamentName,
        order: TournamentOrder,
        moment: &Moment,
    ) -> Result<(), StoreError> {
        let Some(plan) = self.tournaments.get(name).map(|tournament| &tournament.plan) else {
            return Ok(());
        };
        match order {
            TournamentOrder::Meet { place, players, left } => {
                let rules = plan.rules;
                // Another tournament may have just taken one of them.
                if !players.iter().all(|player| self.guests().is_free(player)) {
                    return Ok(());
                }
                let kind = ContestKind::Tournament {
                    name: name.clone(),
                    left: u32::try_from(left).unwrap_or(u32::MAX),
                };
                let patience = self.settings.patience.tournament;
                let number = self.meet(kind, rules, players, patience, moment)?;
                if let Some(tournament) = self.tournaments.get_mut(name) {
                    tournament.begin(number, place);
                }
                Ok(())
            }
            TournamentOrder::Crown(champion) => match plan.prize.clone() {
                Some(prize) => self.give_prize(&champion, prize),
                None => Ok(()),
            },
        }
    }

    /// Gives something to a player for ever.
    pub(super) fn give_prize(&mut self, player: &PublicKey, prize: String) -> Result<(), StoreError> {
        self.change(player, |account| {
            account.prizes.insert(prize);
        })?;
        self.tell_prizes(player);
        Ok(())
    }

    /// Tells a player everything that they have won.
    pub(super) fn tell_prizes(&mut self, player: &PublicKey) {
        if let Some(account) = self.accounts.get(player) {
            let prizes = self.given.prizes.known(&account.prizes);
            self.tell(*player, ServerMessage::Prizes(prizes));
        }
    }

    /// What a player sees of the tournaments.
    pub(super) fn tournaments_of(&self, player: &PublicKey, moment: &Moment) -> Vec<TournamentState> {
        let guests = self.guests();
        let states = self.tournaments.iter().map(|(name, tournament)| {
            let prize = tournament.plan.prize.as_ref();
            let prize = prize.and_then(|prize| self.given.prizes.get(prize));
            let prize = prize.map(|prize| prize.titles.clone());
            tournament.state(name, player, prize, moment, &guests)
        });
        states.collect()
    }

    /// Remembers where a tournament is, which the players are told.
    fn keep_tournament(&mut self, name: &TournamentName) -> Result<(), StoreError> {
        self.are_tournaments_new = true;
        match self.tournaments.get(name) {
            Some(tournament) => self.store.keep_tournament(name, tournament.stored()),
            None => Ok(()),
        }
    }
}
