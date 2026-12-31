use std::collections::BTreeMap;

use capsule_network::service::ContestRules;
use jiff::{ToSpan as _, ZonedDateTime};
use serde::{Deserialize, Serialize};

/// What a tournament is, whoever plays it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TournamentPlan {
    /// What the players read, by language.
    pub titles: BTreeMap<String, String>,
    /// Most players.
    pub size: usize,
    /// Fewest players it starts with.
    #[serde(default = "fewest")]
    pub least: usize,
    /// When it starts, or nothing when it does once it is full.
    #[serde(default)]
    pub starts: Option<ZonedDateTime>,
    /// Days after which it comes back, or nothing when it is played once.
    #[serde(default)]
    pub every_days: Option<u16>,
    /// What its battles are played with.
    pub rules: ContestRules,
    /// The folder of what its winner gets.
    #[serde(default)]
    pub prize: Option<String>,
}

impl TournamentPlan {
    /// Most players of a tournament.
    pub const LARGEST: usize = 64;
    /// Fewest players of a tournament.
    pub const SMALLEST: usize = 2;
    /// The one that the server writes the first time.
    pub const USUAL: &str = include_str!("../../settings/tournaments/express.toml");

    /// Whether it has as many players as it should.
    #[must_use]
    pub fn is_right(&self) -> bool {
        (Self::SMALLEST..=Self::LARGEST).contains(&self.size)
            && (Self::SMALLEST..=self.size).contains(&self.least)
            && self.every_days != Some(0)
    }

    /// The first time it starts after a moment, or nothing when it never does or starts once it is full.
    #[must_use]
    pub fn next_start(&self, now: &ZonedDateTime) -> Option<ZonedDateTime> {
        let first = self.starts.as_ref()?;
        if first > now {
            return Some(first.clone());
        }
        // The hour stays the same when the clocks change.
        let days = i64::from(self.every_days?);
        (1..)
            .map_while(|times| first.checked_add((days * times).days()).ok())
            .find(|start| start > now)
    }
}

const fn fewest() -> usize {
    TournamentPlan::SMALLEST
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> ZonedDateTime {
        text.parse().expect("a moment")
    }

    #[test]
    fn the_usual_tournament_starts_once_it_is_full() {
        let plan: TournamentPlan = toml::from_str(TournamentPlan::USUAL).expect("a tournament");
        assert!(plan.is_right());
        assert_eq!(plan.next_start(&at("2027-01-01T00:00:00[Europe/Paris]")), None);
    }

    #[test]
    fn a_tournament_comes_back_at_the_same_hour() {
        let weekly = format!(
            "starts = \"2027-03-20T21:00:00[Europe/Paris]\"\nevery_days = 7\n{}",
            TournamentPlan::USUAL
        );
        let plan: TournamentPlan = toml::from_str(&weekly).expect("a tournament");
        let next = |now: &str| plan.next_start(&at(now)).expect("another time");
        assert_eq!(
            next("2027-01-01T00:00:00[Europe/Paris]"),
            at("2027-03-20T21:00:00[Europe/Paris]")
        );
        // The clocks change on the 28th.
        assert_eq!(
            next("2027-03-27T21:00:00[Europe/Paris]"),
            at("2027-04-03T21:00:00[Europe/Paris]")
        );
        let once = TournamentPlan {
            every_days: None,
            ..plan.clone()
        };
        assert_eq!(once.next_start(&at("2027-03-27T00:00:00[Europe/Paris]")), None);
        for (size, least) in [(1, 2), (65, 2), (8, 9), (8, 1)] {
            assert!(
                !TournamentPlan {
                    size,
                    least,
                    ..plan.clone()
                }
                .is_right(),
                "{size} {least}"
            );
        }
    }
}
