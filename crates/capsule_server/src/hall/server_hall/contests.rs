use std::time::Duration;

use capsule_network::account::PublicKey;
use capsule_network::fingerprint::Fingerprint;
use capsule_network::service::{
    Contest, ContestKind, ContestNumber, ContestOutcome, ContestPlayer, ContestReport, ContestRules,
    ServerMessage, ServerRefusal, Verdict,
};
use tracing::info;

use super::ServerHall;
use crate::contest::{Judgement, RunningContest, points_won};
use crate::hall::Moment;
use crate::hall::seeker::Seeker;
use crate::store::{StoreError, StoredContest};
use crate::tournament::KnownPlayers as _;

impl ServerHall {
    /// Finds somebody for a player to play a ranked battle with, or lets them wait for the next one.
    pub(super) fn seek(
        &mut self,
        player: PublicKey,
        fingerprint: Fingerprint,
        moment: &Moment,
    ) -> Result<(), StoreError> {
        if self.maintenance.is_some() {
            self.tell(player, ServerMessage::Refused(ServerRefusal::Maintenance));
            return Ok(());
        }
        let is_awaited = self
            .tournaments
            .values()
            .any(|tournament| tournament.awaits(&player));
        if is_awaited || !self.guests().is_free(&player) {
            self.tell(player, ServerMessage::Refused(ServerRefusal::AlreadyPlaying));
            return Ok(());
        }
        self.seekers.retain(|seeker| seeker.player != player);
        let first = self
            .seekers
            .iter()
            .find(|seeker| seeker.fingerprint == fingerprint);
        if let Some(first) = first.map(|seeker| seeker.player) {
            let ranking = self.settings.ranking;
            let patience = self.settings.patience.meeting;
            self.meet(
                ContestKind::Ranked,
                ranking.rules,
                [first, player],
                patience,
                moment,
            )?;
        } else {
            info!(
                name = self.name(&player),
                "a player waits for somebody to play with"
            );
            self.seekers.push(Seeker { player, fingerprint });
            self.tell(player, ServerMessage::Seeking(true));
        }
        Ok(())
    }

    /// Tells two players that they have a battle to play, the first one keeping the party of both.
    pub(super) fn meet(
        &mut self,
        kind: ContestKind,
        rules: ContestRules,
        players: [PublicKey; 2],
        patience: u32,
        moment: &Moment,
    ) -> Result<ContestNumber, StoreError> {
        self.seekers.retain(|seeker| !players.contains(&seeker.player));
        let number = self.store.next_contest()?;
        let [first, second] = players.map(|player| self.name(&player));
        info!(%number, ?kind, first, second, "two players have to meet");
        let until = moment.now + Duration::from_secs(patience.into());
        self.contests
            .insert(number, RunningContest::new(kind, rules, players, until));
        for player in players {
            self.tell_contests(player, moment);
        }
        Ok(number)
    }

    /// Tells a player whom they have to meet, which those who come back have to be told again.
    pub(super) fn tell_contests(&mut self, player: PublicKey, moment: &Moment) {
        let awaiting = self.contests.iter().filter(|(_, contest)| !contest.has_started());
        let told = awaiting.filter_map(|(number, contest)| {
            let rank = contest.rank(&player)?;
            let opponent = self.accounts.get(&contest.players[1 - rank])?;
            Some(Contest {
                number: *number,
                kind: contest.kind.clone(),
                rules: contest.rules,
                opponent: ContestPlayer {
                    name: opponent.name.clone(),
                    key: opponent.key,
                    points: opponent.points,
                },
                is_host: rank == 0,
                patience: contest.patience(moment.now),
            })
        });
        for contest in told.collect::<Vec<_>>() {
            self.tell(player, ServerMessage::Meet(Box::new(contest)));
        }
    }

    /// A player is where a contest starts.
    pub(super) fn come(&mut self, player: &PublicKey, number: ContestNumber) {
        if let Some((contest, rank)) = self.seat(player, number) {
            contest.come(rank);
        }
    }

    /// The battle of a contest starts.
    pub(super) fn start(&mut self, player: &PublicKey, number: ContestNumber, moment: &Moment) {
        let patience = self.settings.patience;
        if let Some((contest, rank)) = self.seat(player, number) {
            contest.start(rank, moment.now + patience.battle(contest.rules.seconds));
        }
    }

    /// A player tells how a contest ends, or tells it again because they have not heard the verdict.
    pub(super) fn take_report(
        &mut self,
        player: PublicKey,
        number: ContestNumber,
        report: ContestReport,
        moment: &Moment,
    ) -> Result<(), StoreError> {
        let patience = Duration::from_secs(self.settings.patience.report.into());
        if let Some((contest, rank)) = self.seat(&player, number) {
            contest.report(rank, report, moment.now + patience);
            return Ok(());
        }
        let known = self.store.contest(number)?;
        let verdict = known.and_then(|contest| self.verdict(&player, number, &contest));
        // The server has started again since the contest, which nobody can judge any more.
        let answer = verdict.map_or(ServerMessage::Forgotten(number), |verdict| {
            ServerMessage::Judged(Box::new(verdict))
        });
        self.tell(player, answer);
        Ok(())
    }

    /// A contest that is not over, and the rank of a player in it.
    fn seat(&mut self, player: &PublicKey, number: ContestNumber) -> Option<(&mut RunningContest, usize)> {
        let contest = self.contests.get_mut(&number)?;
        let rank = contest.rank(player)?;
        Some((contest, rank))
    }

    /// Ends every contest whose end is known.
    pub(super) fn end_contests(&mut self, moment: &Moment) -> Result<(), StoreError> {
        let over = self.contests.iter().filter_map(|(number, contest)| {
            let judgement = contest.judgement(moment.now)?;
            Some((*number, judgement))
        });
        let over: Vec<_> = over.collect();
        for (number, judgement) in over {
            if let Some(contest) = self.contests.remove(&number) {
                self.end_contest(number, &contest, judgement, moment)?;
            }
        }
        Ok(())
    }

    fn end_contest(
        &mut self,
        number: ContestNumber,
        contest: &RunningContest,
        judgement: Judgement,
        moment: &Moment,
    ) -> Result<(), StoreError> {
        let points = contest.players.map(|player| self.guests().points(&player));
        let change = match contest.kind {
            ContestKind::Ranked => {
                let change = points_won(points, judgement, self.settings.ranking.step);
                self.count(contest, judgement, change)?;
                change
            }
            ContestKind::Tournament { .. } => 0,
        };
        let stored = StoredContest {
            kind: contest.kind.clone(),
            players: contest.players,
            outcome: judgement.outcome(0),
            change,
            ended_at: moment.seconds(),
        };
        info!(%number, outcome = ?stored.outcome, change, "a contest is over, as its first player sees it");
        self.store.keep_contest(number, &stored)?;
        for player in contest.players {
            if let Some(verdict) = self.verdict(&player, number, &stored) {
                self.tell(player, ServerMessage::Judged(Box::new(verdict)));
            }
        }
        if let ContestKind::Tournament { name, .. } = &contest.kind {
            self.settle_match(name, number, judgement, points)?;
        }
        Ok(())
    }

    /// The name of a player in the log.
    fn name(&self, player: &PublicKey) -> String {
        let account = self.accounts.get(player);
        account
            .map(|account| account.name.to_string())
            .unwrap_or_default()
    }

    /// What a contest that is over is for one of its players.
    fn verdict(&self, player: &PublicKey, number: ContestNumber, contest: &StoredContest) -> Option<Verdict> {
        let rank = contest.players.iter().position(|own| own == player)?;
        let is_first = rank == 0;
        Some(Verdict {
            number,
            kind: contest.kind.clone(),
            opponent: self.accounts.get(&contest.players[1 - rank])?.name.clone(),
            outcome: if is_first {
                contest.outcome
            } else {
                contest.outcome.reversed()
            },
            change: if is_first { contest.change } else { -contest.change },
            standing: self.ranking.standing(self.accounts.get(player)?),
        })
    }

    /// Gives both players what a ranked battle is worth.
    fn count(
        &mut self,
        contest: &RunningContest,
        judgement: Judgement,
        change: i32,
    ) -> Result<(), StoreError> {
        for (rank, player) in contest.players.iter().enumerate() {
            let Some(account) = self.accounts.get_mut(player) else {
                continue;
            };
            match judgement.outcome(rank) {
                ContestOutcome::Won => account.wins += 1,
                ContestOutcome::Lost => account.losses += 1,
                ContestOutcome::Drawn => account.draws += 1,
                ContestOutcome::Void => continue,
            }
            account.points += if rank == 0 { change } else { -change };
            self.ranking.place(account);
        }
        let changed: Vec<_> = contest
            .players
            .iter()
            .filter_map(|player| self.accounts.get(player))
            .collect();
        self.store.keep(&changed)
    }
}
