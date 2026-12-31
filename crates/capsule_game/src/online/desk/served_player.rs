use std::time::{Duration, Instant};

use capsule_network::service::{
    RankedPlayer, ServerMessage, ServerRefusal, Standing, TournamentState, Verdict,
};

use super::{DeskNotice, DeskTrouble, Summons};

const SECONDS_PER_MINUTE: u64 = 60;

/// What the server that keeps the accounts has told the player.
#[derive(Debug, Default)]
pub(super) struct ServedPlayer {
    /// Whether the server is there.
    pub(super) is_there: bool,
    /// What the player has done in the battles that count.
    pub(super) standing: Standing,
    /// When it closes for a while, or has, which holds until it is there again.
    pub(super) maintenance: Option<Instant>,
    /// The best players, once the player has asked for them.
    pub(super) ranking: Option<Vec<RankedPlayer>>,
    /// The tournaments, and when the server has told where they are.
    pub(super) tournaments: Option<(Vec<TournamentState>, Instant)>,
    /// Whether the player looks for somebody to play a ranked battle with.
    pub(super) is_seeking: bool,
    /// The battle that the player has to play.
    pub(super) summons: Option<Summons>,
    /// What the last battle has changed, until the player has read it.
    pub(super) verdict: Option<Verdict>,
}

/// What becomes of the player once the server has told something.
#[derive(Debug)]
pub(super) enum ServedStep {
    /// Nothing more.
    Nothing,
    /// The player has something to be told wherever they are.
    Notice(DeskNotice),
    /// What the player has asked is not done.
    Trouble(DeskTrouble),
    /// The server has to be asked again to find somebody, since it does not remember it.
    SeeksAgain,
}

impl ServedPlayer {
    /// Learns what the server tells.
    pub(super) fn hear(&mut self, message: ServerMessage, now: Instant) -> ServedStep {
        match message {
            ServerMessage::Welcome(welcome) => {
                self.is_there = true;
                self.maintenance = None;
                self.standing = welcome.standing;
                self.tournaments = Some((welcome.tournaments, now));
                if self.is_seeking {
                    return ServedStep::SeeksAgain;
                }
            }
            ServerMessage::Refused(refusal) => {
                self.is_seeking &= refusal != ServerRefusal::AlreadyPlaying;
                return ServedStep::Trouble(DeskTrouble::Server(refusal));
            }
            ServerMessage::Seeking(is_seeking) => self.is_seeking = is_seeking,
            ServerMessage::Meet(contest) => return self.summon(Summons::new(*contest, now)),
            ServerMessage::Judged(verdict) => {
                self.standing = verdict.standing;
                self.summons
                    .take_if(|summons| summons.contest.number == verdict.number);
                self.verdict = Some(*verdict);
            }
            ServerMessage::Forgotten(number) => {
                self.summons.take_if(|summons| summons.contest.number == number);
                return ServedStep::Trouble(DeskTrouble::Forgotten);
            }
            ServerMessage::Ranking { players, own } => {
                self.ranking = Some(players);
                self.standing = own;
            }
            ServerMessage::Tournaments(tournaments) => self.tournaments = Some((tournaments, now)),
            ServerMessage::Maintenance(None) => self.maintenance = None,
            ServerMessage::Maintenance(Some(seconds)) => {
                let left = Duration::from_secs(seconds.into());
                self.maintenance = Some(now + left);
                self.is_seeking = false;
                return ServedStep::Notice(DeskNotice::Maintenance(minutes_of(left)));
            }
            // The link uses the first two by itself, and what the player has won is kept elsewhere.
            ServerMessage::TurnedAway(_) | ServerMessage::Found { .. } | ServerMessage::Prizes(_) => {}
        }
        ServedStep::Nothing
    }

    /// Learns whom the player has to meet, which the server tells again to those who come back.
    fn summon(&mut self, summons: Summons) -> ServedStep {
        self.is_seeking = false;
        if let Some(known) = &mut self.summons
            && known.contest.number == summons.contest.number
        {
            known.until = summons.until;
            return ServedStep::Nothing;
        }
        let opponent = summons.contest.opponent.name.clone();
        self.verdict = None;
        self.summons = Some(summons);
        ServedStep::Notice(DeskNotice::Summoned(opponent))
    }

    /// Minutes before the server closes for a while, which are none once it has, or nothing when it does not.
    pub(super) fn minutes_left(&self, now: Instant) -> Option<u64> {
        let left = self.maintenance.map(|at| at.saturating_duration_since(now));
        left.map(minutes_of)
    }

    /// Learns whether the server is there.
    pub(super) const fn see(&mut self, is_there: bool) {
        self.is_there = is_there;
        self.is_seeking &= is_there;
    }
}

/// Minutes of some time, the one that has begun counting as a whole one.
const fn minutes_of(time: Duration) -> u64 {
    time.as_secs().div_ceil(SECONDS_PER_MINUTE)
}

#[cfg(test)]
mod tests {
    use capsule_network::account::PublicKey;
    use capsule_network::service::{
        Contest, ContestKind, ContestNumber, ContestOutcome, ContestPlayer, ContestReport, ContestRules,
        ServerWelcome,
    };

    use super::*;

    fn contest(number: u64) -> Contest {
        Contest {
            number: ContestNumber(number),
            kind: ContestKind::Ranked,
            rules: ContestRules {
                energy: 2000,
                seconds: 600,
                level: 4,
            },
            opponent: ContestPlayer {
                name: "Mana".parse().expect("a name"),
                key: PublicKey::new([2; PublicKey::BYTES]),
                points: 1000,
            },
            is_host: true,
            patience: 60,
        }
    }

    #[test]
    fn a_battle_is_there_until_the_server_tells_how_it_ends() {
        let now = Instant::now();
        let mut served = ServedPlayer::default();
        served.see(true);
        served.hear(ServerMessage::Seeking(true), now);
        assert!(served.is_seeking);
        let step = served.hear(ServerMessage::Meet(Box::new(contest(3))), now);
        assert!(matches!(step, ServedStep::Notice(DeskNotice::Summoned(_))));
        assert!(!served.is_seeking);
        let summons = served.summons.as_mut().expect("a battle");
        summons.port = Some(1);
        assert_eq!(summons.report_of(Some(1)), ContestReport::Won);
        assert_eq!(summons.report_of(Some(0)), ContestReport::Lost);
        assert_eq!(summons.report_of(None), ContestReport::Drawn);
        summons.report = Some(ContestReport::Won);
        // The server says it again to a computer that comes back.
        let step = served.hear(ServerMessage::Meet(Box::new(contest(3))), now);
        assert!(matches!(step, ServedStep::Nothing));
        assert!(
            served
                .summons
                .as_ref()
                .is_some_and(|summons| summons.report.is_some())
        );
        let verdict = Verdict {
            number: ContestNumber(3),
            kind: ContestKind::Ranked,
            opponent: "Mana".parse().expect("a name"),
            outcome: ContestOutcome::Won,
            change: 16,
            standing: Standing {
                points: 1016,
                ..Standing::default()
            },
        };
        served.hear(ServerMessage::Judged(Box::new(verdict)), now);
        assert!(served.summons.is_none() && served.verdict.is_some());
        assert_eq!(served.standing.points, 1016);
    }

    #[test]
    fn a_player_who_looks_for_somebody_goes_on_when_the_server_comes_back() {
        let now = Instant::now();
        let welcome = || {
            ServerMessage::Welcome(Box::new(ServerWelcome {
                name: "Kou".parse().expect("a name"),
                friends: capsule_network::friend::FriendBook::default(),
                standing: Standing::default(),
                prizes: Vec::new(),
                gifts: Vec::new(),
                tournaments: Vec::new(),
            }))
        };
        let mut served = ServedPlayer::default();
        assert!(matches!(served.hear(welcome(), now), ServedStep::Nothing));
        served.hear(ServerMessage::Seeking(true), now);
        assert!(matches!(served.hear(welcome(), now), ServedStep::SeeksAgain));
        let step = served.hear(ServerMessage::Maintenance(Some(90)), now);
        assert!(matches!(step, ServedStep::Notice(DeskNotice::Maintenance(2))));
        assert!(!served.is_seeking);
        served.see(false);
        // It is still known once the server has gone, and until it is there again.
        assert_eq!(served.minutes_left(now + Duration::from_secs(600)), Some(0));
        served.hear(welcome(), now);
        assert_eq!(served.minutes_left(now), None);
        served.hear(ServerMessage::Seeking(true), now);
        served.see(false);
        assert!(!served.is_seeking);
        assert!(matches!(served.hear(welcome(), now), ServedStep::Nothing));
    }
}
