use std::collections::BTreeMap;
use std::time::Duration;

use capsule_network::account::PublicKey;
use capsule_network::fingerprint::Fingerprint;
use capsule_network::service::{
    BracketMatch, ContestNumber, ServerRefusal, TournamentName, TournamentState, TournamentStep,
};
use jiff::ZonedDateTime;

use super::{Bracket, KnownPlayers, MatchPlace, TournamentOrder};
use crate::contest::Judgement;
use crate::hall::Moment;
use crate::settings::{Patience, TournamentPlan};
use crate::store::{StoredTournament, TournamentStage};

/// Times that a match without any winner is played again before the ranking tells who goes on.
const MOST_REPLAYS: u32 = 1;

/// A tournament, from the players who enter to the last match.
#[derive(Debug, Clone)]
pub struct RunningTournament {
    /// What it is.
    pub plan: TournamentPlan,
    /// What the server remembers of it.
    stored: StoredTournament,
    /// When it starts, or nothing when it does once it is full.
    starts_at: Option<ZonedDateTime>,
    /// The game of those who have entered since the server runs.
    fingerprint: Option<Fingerprint>,
    /// The matches that are being played.
    contests: BTreeMap<ContestNumber, MatchPlace>,
    /// How many times each match has been played for nothing.
    replays: BTreeMap<MatchPlace, u32>,
    /// Since when somebody is awaited for each match.
    absences: BTreeMap<MatchPlace, Duration>,
}

impl RunningTournament {
    /// A tournament that goes on from what the server remembers of it.
    #[must_use]
    pub fn new(plan: TournamentPlan, stored: StoredTournament, moment: &Moment) -> Self {
        Self {
            starts_at: plan.next_start(&moment.clock),
            plan,
            stored,
            fingerprint: None,
            contests: BTreeMap::new(),
            replays: BTreeMap::new(),
            absences: BTreeMap::new(),
        }
    }

    /// What the server has to remember.
    #[must_use]
    pub const fn stored(&self) -> &StoredTournament {
        &self.stored
    }

    /// Lets a player in, and tells whether they were not there.
    ///
    /// # Errors
    /// Fails when nobody can enter any more, or when the player does not have the game of the others.
    pub fn enter(&mut self, player: PublicKey, fingerprint: Fingerprint) -> Result<bool, ServerRefusal> {
        if !matches!(self.stored.stage, TournamentStage::Open) {
            return Err(ServerRefusal::ClosedTournament);
        }
        if self.stored.entrants.contains(&player) {
            return Ok(false);
        }
        if self.stored.entrants.len() >= self.plan.size {
            return Err(ServerRefusal::FullTournament);
        }
        if self
            .fingerprint
            .as_ref()
            .is_some_and(|known| *known != fingerprint)
        {
            return Err(ServerRefusal::OtherGame);
        }
        self.fingerprint = Some(fingerprint);
        self.stored.entrants.push(player);
        Ok(true)
    }

    /// Lets a player go before the tournament starts, and tells whether they were there.
    pub fn withdraw(&mut self, player: &PublicKey) -> bool {
        if !matches!(self.stored.stage, TournamentStage::Open) {
            return false;
        }
        let count = self.stored.entrants.len();
        self.stored.entrants.retain(|entrant| entrant != player);
        if self.stored.entrants.is_empty() {
            self.fingerprint = None;
        }
        self.stored.entrants.len() != count
    }

    /// Follows a player who is not online any more, and tells whether something changes.
    ///
    /// They keep their place when the tournament has an hour.
    pub fn lose(&mut self, player: &PublicKey) -> bool {
        self.plan.starts.is_none() && self.withdraw(player)
    }

    /// Whether a player still has a match to play.
    #[must_use]
    pub fn awaits(&self, player: &PublicKey) -> bool {
        match &self.stored.stage {
            TournamentStage::Playing(bracket) => bracket.open().any(|(_, players)| players.contains(player)),
            TournamentStage::Open | TournamentStage::Over { .. } => false,
        }
    }

    /// Remembers that a match is being played.
    pub fn begin(&mut self, number: ContestNumber, place: MatchPlace) {
        self.contests.insert(number, place);
        self.absences.remove(&place);
    }

    /// Uses the end of a match, and tells whether it is one of the tournament.
    ///
    /// A match without any winner is played again, after which the best player of the ranking goes on.
    pub fn settle(&mut self, number: ContestNumber, judgement: Judgement, points: [i32; 2]) -> bool {
        let Some(place) = self.contests.remove(&number) else {
            return false;
        };
        let TournamentStage::Playing(bracket) = &mut self.stored.stage else {
            return false;
        };
        let best = usize::from(points[1] > points[0]);
        match judgement {
            Judgement::Won(winner) => bracket.settle(place, winner),
            Judgement::Drawn | Judgement::Void => {
                let replays = self.replays.entry(place).or_default();
                if *replays < MOST_REPLAYS {
                    *replays += 1;
                } else {
                    bracket.settle(place, best);
                }
            }
        }
        true
    }

    /// Does what the moment asks for, and gives what the server has to do unless nothing has changed.
    pub fn follow(
        &mut self,
        moment: &Moment,
        patience: Patience,
        players: &impl KnownPlayers,
    ) -> Option<Vec<TournamentOrder>> {
        match &mut self.stored.stage {
            TournamentStage::Open => self.follow_entrants(moment, players).then(Vec::new),
            TournamentStage::Playing(_) => {
                self.follow_matches(moment, Duration::from_secs(patience.tournament.into()), players)
            }
            TournamentStage::Over { ended_at, .. } => {
                let is_shown = moment.seconds() < ended_at.saturating_add(patience.glory.into());
                let comes_back = self.plan.starts.is_none() || self.starts_at.is_some();
                if is_shown || !comes_back {
                    return None;
                }
                self.stored = StoredTournament::default();
                Some(Vec::new())
            }
        }
    }

    /// Starts when it is time to, and tells whether it does.
    fn follow_entrants(&mut self, moment: &Moment, players: &impl KnownPlayers) -> bool {
        let is_time = match &self.starts_at {
            Some(start) => *start <= moment.clock,
            None => self.plan.starts.is_none() && self.stored.entrants.len() >= self.plan.size,
        };
        if !is_time {
            return false;
        }
        self.starts_at = self.plan.next_start(&moment.clock);
        let there = self
            .stored
            .entrants
            .iter()
            .filter(|player| players.is_there(player));
        let mut seeds: Vec<_> = there.copied().collect();
        // The first ones to enter come first among those who have as many points.
        seeds.sort_by_key(|player| std::cmp::Reverse(players.points(player)));
        self.replays.clear();
        self.stored.stage = if seeds.len() >= self.plan.least {
            TournamentStage::Playing(Bracket::new(&seeds))
        } else {
            TournamentStage::Over {
                bracket: None,
                ended_at: moment.seconds(),
            }
        };
        self.stored.entrants = seeds;
        self.fingerprint = None;
        true
    }

    fn follow_matches(
        &mut self,
        moment: &Moment,
        meeting: Duration,
        players: &impl KnownPlayers,
    ) -> Option<Vec<TournamentOrder>> {
        let TournamentStage::Playing(bracket) = &mut self.stored.stage else {
            return None;
        };
        if let Some(champion) = bracket.champion() {
            let bracket = Some(bracket.clone());
            self.stored.stage = TournamentStage::Over {
                bracket,
                ended_at: moment.seconds(),
            };
            return Some(vec![TournamentOrder::Crown(champion)]);
        }
        let mut orders = Vec::new();
        let mut has_changed = false;
        let open: Vec<_> = bracket.open().collect();
        for (place, pair) in open {
            if self.contests.values().any(|playing| *playing == place) {
                continue;
            }
            let there = pair.map(|player| players.is_there(&player));
            if there == [true, true] {
                self.absences.remove(&place);
                if pair.iter().all(|player| players.is_free(player)) {
                    let left = bracket.left(place);
                    orders.push(TournamentOrder::Meet {
                        place,
                        players: pair,
                        left,
                    });
                }
                continue;
            }
            let since = *self.absences.entry(place).or_insert(moment.now);
            if moment.now.saturating_sub(since) >= meeting {
                self.absences.remove(&place);
                let points = pair.map(|player| players.points(&player));
                let best = usize::from(points[1] > points[0]);
                bracket.settle(
                    place,
                    if there == [false, false] {
                        best
                    } else {
                        usize::from(there[1])
                    },
                );
                has_changed = true;
            }
        }
        (has_changed || !orders.is_empty()).then_some(orders)
    }

    /// What a player sees of it.
    #[must_use]
    pub fn state(
        &self,
        name: &TournamentName,
        player: &PublicKey,
        prize: Option<BTreeMap<String, String>>,
        moment: &Moment,
        players: &impl KnownPlayers,
    ) -> TournamentState {
        let named = |player: &PublicKey| players.name(player);
        let bracket = match &self.stored.stage {
            TournamentStage::Open => None,
            TournamentStage::Playing(bracket) => Some(bracket),
            TournamentStage::Over { bracket, .. } => bracket.as_ref(),
        };
        let rounds = bracket
            .map_or(&[] as &[_], Bracket::rounds)
            .iter()
            .map(|matches| {
                let matches = matches.iter().map(|pairing| BracketMatch {
                    players: pairing.players.map(|player| player.as_ref().and_then(named)),
                    winner: pairing.winner.and_then(|winner| u8::try_from(winner).ok()),
                });
                matches.collect()
            });
        TournamentState {
            name: name.clone(),
            titles: self.plan.titles.clone(),
            rules: self.plan.rules,
            step: match &self.stored.stage {
                TournamentStage::Open => TournamentStep::Open {
                    starts_in: self.starts_at.as_ref().map(|start| moment.seconds_before(start)),
                },
                TournamentStage::Playing(_) => TournamentStep::Playing,
                TournamentStage::Over { .. } => TournamentStep::Over,
            },
            size: u32::try_from(self.plan.size).unwrap_or(u32::MAX),
            players: self.stored.entrants.iter().filter_map(named).collect(),
            is_in: self.stored.entrants.contains(player),
            rounds: rounds.collect(),
            prize,
            champion: bracket.and_then(Bracket::champion).as_ref().and_then(named),
        }
    }
}

#[cfg(test)]
mod tests;
