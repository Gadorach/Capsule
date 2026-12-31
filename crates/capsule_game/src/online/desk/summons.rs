use std::time::{Duration, Instant};

use capsule_network::service::{Contest, ContestReport};

/// A battle that the server has given to the player, until it has told how it ends.
#[derive(Debug, Clone)]
pub(super) struct Summons {
    /// What the server tells of it.
    pub(super) contest: Contest,
    /// When the player has lost it if they are not there.
    pub(super) until: Instant,
    /// Whether the player has gone where it starts.
    pub(super) is_met: bool,
    /// Controller of the player, once the battle has started.
    pub(super) port: Option<usize>,
    /// What the player has told the server of its end.
    pub(super) report: Option<ContestReport>,
}

impl Summons {
    /// A battle that the server has just given.
    pub(super) fn new(contest: Contest, now: Instant) -> Self {
        Self {
            until: now + Duration::from_secs(contest.patience.into()),
            contest,
            is_met: false,
            port: None,
            report: None,
        }
    }

    /// What the player tells of the end of the battle, whose winner is known by their controller.
    pub(super) fn report_of(&self, winner: Option<usize>) -> ContestReport {
        match winner {
            None => ContestReport::Drawn,
            Some(winner) if self.port == Some(winner) => ContestReport::Won,
            Some(_) => ContestReport::Lost,
        }
    }
}
