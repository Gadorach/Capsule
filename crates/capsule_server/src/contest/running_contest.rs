use std::time::Duration;

use capsule_network::account::PublicKey;
use capsule_network::service::{ContestKind, ContestReport, ContestRules};

use super::Judgement;

/// A contest that is not over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningContest {
    /// What it is for.
    pub kind: ContestKind,
    /// What it is played with.
    pub rules: ContestRules,
    /// The two players, the first one keeping the party of both.
    pub players: [PublicKey; 2],
    /// Who is where the battle starts.
    came: [bool; 2],
    has_started: bool,
    reports: [Option<ContestReport>; 2],
    /// When what is awaited does not come any more.
    until: Duration,
}

impl RunningContest {
    /// Two players who have until a moment to meet.
    #[must_use]
    pub const fn new(
        kind: ContestKind,
        rules: ContestRules,
        players: [PublicKey; 2],
        until: Duration,
    ) -> Self {
        Self {
            kind,
            rules,
            players,
            came: [false; 2],
            has_started: false,
            reports: [None; 2],
            until,
        }
    }

    /// The rank of one of the players.
    #[must_use]
    pub fn rank(&self, player: &PublicKey) -> Option<usize> {
        self.players.iter().position(|own| own == player)
    }

    /// Seconds before what is awaited does not come any more.
    #[must_use]
    pub fn patience(&self, now: Duration) -> u32 {
        let left = self.until.saturating_sub(now).as_secs();
        u32::try_from(left).unwrap_or(u32::MAX)
    }

    /// Whether the battle has started.
    #[must_use]
    pub const fn has_started(&self) -> bool {
        self.has_started
    }

    /// A player is where the battle starts.
    pub fn come(&mut self, player: usize) {
        self.came[player] = true;
    }

    /// The battle starts, which lasts until a moment at most.
    pub fn start(&mut self, player: usize, until: Duration) {
        self.come(player);
        if !self.has_started {
            self.has_started = true;
            self.until = until;
        }
    }

    /// A player tells how it ends, the other one having until a moment to do the same.
    pub fn report(&mut self, player: usize, report: ContestReport, until: Duration) {
        if self.reports[player].is_none() {
            self.reports[player] = Some(report);
            self.until = self.until.min(until);
        }
    }

    /// How it ends, once it is known or once nothing comes any more.
    #[must_use]
    pub fn judgement(&self, now: Duration) -> Option<Judgement> {
        let is_told = self.reports.iter().all(Option::is_some);
        let has_left = self.reports.contains(&Some(ContestReport::GivenUp));
        if !is_told && !has_left && now < self.until {
            return None;
        }
        let is_silent = self.reports.iter().all(Option::is_none);
        Some(match self.came {
            // The one who is not there loses.
            [true, false] if is_silent && !self.has_started => Judgement::Won(0),
            [false, true] if is_silent && !self.has_started => Judgement::Won(1),
            _ => Judgement::of(self.reports),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEETING: Duration = Duration::from_secs(60);
    const END: Duration = Duration::from_secs(900);

    fn contest() -> RunningContest {
        let rules = ContestRules {
            energy: 2000,
            seconds: 300,
            level: 4,
        };
        let players = [1, 2].map(|key| PublicKey::new([key; PublicKey::BYTES]));
        RunningContest::new(ContestKind::Ranked, rules, players, MEETING)
    }

    #[test]
    fn whoever_is_not_there_in_time_loses() {
        let mut contest = contest();
        assert_eq!(contest.judgement(MEETING), Some(Judgement::Void));
        contest.come(1);
        assert_eq!(contest.judgement(Duration::ZERO), None);
        assert_eq!(contest.judgement(MEETING), Some(Judgement::Won(1)));
        // Both are there, but their computers do not find each other.
        contest.come(0);
        assert_eq!(contest.judgement(MEETING), Some(Judgement::Void));
        // One of them does not want to play.
        contest.report(0, ContestReport::GivenUp, MEETING);
        assert_eq!(contest.judgement(Duration::ZERO), Some(Judgement::Won(1)));
    }

    #[test]
    fn a_battle_is_judged_once_both_have_told_its_end_or_when_one_of_them_does_not() {
        let mut contest = contest();
        contest.start(0, END);
        contest.start(1, END * 2);
        assert_eq!(contest.judgement(MEETING), None);
        assert_eq!(contest.judgement(END), Some(Judgement::Void));
        let told = Duration::from_secs(200);
        let patience = Duration::from_secs(230);
        contest.report(0, ContestReport::Won, patience);
        // Nobody changes their mind.
        contest.report(0, ContestReport::Lost, patience);
        assert_eq!(contest.judgement(told), None);
        assert_eq!(contest.judgement(patience), Some(Judgement::Won(0)));
        contest.report(1, ContestReport::Won, patience);
        assert_eq!(contest.judgement(told), Some(Judgement::Void));
    }
}
