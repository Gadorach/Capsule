use std::collections::BTreeSet;

use capsule_network::account::PlayerName;
use capsule_network::service::ContestRules;

use super::*;

const PATIENCE: Patience = Patience {
    meeting: 60,
    tournament: 180,
    report: 20,
    battle: 600,
    glory: 1800,
};

/// The players who are online, all of them having as many points as their number.
#[derive(Default)]
struct Online {
    there: BTreeSet<u8>,
    playing: BTreeSet<u8>,
}

impl KnownPlayers for Online {
    fn is_there(&self, player: &PublicKey) -> bool {
        self.there.contains(&player.as_bytes()[0])
    }

    fn is_free(&self, player: &PublicKey) -> bool {
        !self.playing.contains(&player.as_bytes()[0])
    }

    fn points(&self, player: &PublicKey) -> i32 {
        player.as_bytes()[0].into()
    }

    fn name(&self, player: &PublicKey) -> Option<PlayerName> {
        format!("Player {}", player.as_bytes()[0]).parse().ok()
    }
}

fn key(number: u8) -> PublicKey {
    PublicKey::new([number; PublicKey::BYTES])
}

fn game(sources: u32) -> Fingerprint {
    Fingerprint {
        version: "1.0".parse().expect("a label"),
        sources,
        disc: "disc".parse().expect("a label"),
        content: 0,
    }
}

fn at(clock: &str, now: u64) -> Moment {
    Moment {
        now: Duration::from_secs(now),
        clock: clock.parse().expect("a moment"),
    }
}

const EARLY: &str = "2027-01-09T20:00:00[Europe/Paris]";
const START: &str = "2027-01-09T21:00:00[Europe/Paris]";

fn plan(starts: Option<&str>) -> TournamentPlan {
    TournamentPlan {
        titles: BTreeMap::new(),
        size: 4,
        least: 2,
        starts: starts.map(|starts| starts.parse().expect("a moment")),
        every_days: starts.map(|_| 7),
        rules: ContestRules {
            energy: 2000,
            seconds: 600,
            level: 4,
        },
        prize: None,
    }
}

fn opened(starts: Option<&str>) -> RunningTournament {
    RunningTournament::new(plan(starts), StoredTournament::default(), &at(EARLY, 0))
}

/// The two players of each match that starts, by their numbers.
fn meetings(orders: &[TournamentOrder]) -> Vec<(MatchPlace, [u8; 2], usize)> {
    let meetings = orders.iter().filter_map(|order| match order {
        TournamentOrder::Meet { place, players, left } => {
            Some((*place, players.map(|player| player.as_bytes()[0]), *left))
        }
        TournamentOrder::Crown(_) => None,
    });
    meetings.collect()
}

#[test]
fn a_tournament_starts_once_it_is_full() {
    let mut tournament = opened(None);
    let online = Online {
        there: (1..=5).collect(),
        ..Online::default()
    };
    let moment = at(EARLY, 10);
    assert_eq!(tournament.enter(key(1), game(1)), Ok(true));
    assert_eq!(tournament.enter(key(1), game(1)), Ok(false));
    assert_eq!(tournament.enter(key(2), game(2)), Err(ServerRefusal::OtherGame));
    for player in [2, 3, 4] {
        assert!(tournament.follow(&moment, PATIENCE, &online).is_none());
        assert_eq!(tournament.enter(key(player), game(1)), Ok(true));
    }
    assert_eq!(
        tournament.enter(key(5), game(1)),
        Err(ServerRefusal::FullTournament)
    );
    // Whoever goes gives their place back.
    assert!(tournament.lose(&key(2)));
    assert_eq!(tournament.enter(key(2), game(1)), Ok(true));
    assert_eq!(tournament.follow(&moment, PATIENCE, &online), Some(Vec::new()));
    assert_eq!(
        tournament.enter(key(5), game(1)),
        Err(ServerRefusal::ClosedTournament)
    );
    assert!(tournament.awaits(&key(4)) && !tournament.awaits(&key(5)));

    let orders = tournament
        .follow(&moment, PATIENCE, &online)
        .expect("the first round");
    let first = MatchPlace { round: 0, rank: 0 };
    let second = MatchPlace { round: 0, rank: 1 };
    assert_eq!(meetings(&orders), [(first, [4, 1], 4), (second, [3, 2], 4)]);
    tournament.begin(ContestNumber(1), first);
    tournament.begin(ContestNumber(2), second);
    assert!(tournament.follow(&moment, PATIENCE, &online).is_none());
    assert!(!tournament.settle(ContestNumber(3), Judgement::Won(0), [0, 0]));
    assert!(tournament.settle(ContestNumber(1), Judgement::Won(1), [4, 1]));
    // Nobody wins: the match is played again, then the best player goes on.
    assert!(tournament.settle(ContestNumber(2), Judgement::Drawn, [3, 2]));
    let orders = tournament
        .follow(&moment, PATIENCE, &online)
        .expect("a second try");
    assert_eq!(meetings(&orders), [(second, [3, 2], 4)]);
    tournament.begin(ContestNumber(4), second);
    assert!(tournament.settle(ContestNumber(4), Judgement::Void, [3, 2]));
    let orders = tournament
        .follow(&moment, PATIENCE, &online)
        .expect("the last match");
    let last = MatchPlace { round: 1, rank: 0 };
    assert_eq!(meetings(&orders), [(last, [1, 3], 2)]);
    tournament.begin(ContestNumber(5), last);
    assert!(tournament.settle(ContestNumber(5), Judgement::Won(0), [1, 3]));
    let orders = tournament.follow(&moment, PATIENCE, &online);
    assert_eq!(orders, Some(vec![TournamentOrder::Crown(key(1))]));
    let name = "express".parse().expect("a name");
    let state = tournament.state(&name, &key(1), None, &moment, &online);
    assert_eq!(state.champion, online.name(&key(1)));
    assert_eq!((state.step, state.rounds.len()), (TournamentStep::Over, 2));
    // It opens again after a while.
    assert!(tournament.follow(&moment, PATIENCE, &online).is_none());
    let later = at("2027-01-09T20:31:00[Europe/Paris]", 1900);
    assert_eq!(tournament.follow(&later, PATIENCE, &online), Some(Vec::new()));
    assert_eq!(tournament.enter(key(5), game(2)), Ok(true));
}

#[test]
fn a_tournament_that_has_an_hour_waits_for_it() {
    let mut tournament = opened(Some(START));
    let mut online = Online {
        there: [1, 2, 3].into(),
        ..Online::default()
    };
    for player in [1, 2, 3, 4] {
        assert_eq!(tournament.enter(key(player), game(1)), Ok(true));
    }
    // A player who goes keeps their place.
    assert!(!tournament.lose(&key(1)));
    assert!(tournament.follow(&at(EARLY, 0), PATIENCE, &online).is_none());
    let name = "weekly".parse().expect("a name");
    let state = tournament.state(&name, &key(4), None, &at(EARLY, 0), &online);
    assert_eq!(
        state.step,
        TournamentStep::Open {
            starts_in: Some(3600)
        }
    );
    assert!(state.is_in);

    let start = at(START, 3600);
    assert_eq!(tournament.follow(&start, PATIENCE, &online), Some(Vec::new()));
    // Only those who are there play, the best one having nobody to meet at first.
    assert!(!tournament.awaits(&key(4)) && !tournament.awaits(&key(3)));
    let orders = tournament.follow(&start, PATIENCE, &online).expect("a match");
    assert_eq!(meetings(&orders).len(), 1);
    // One of them goes before the match, and comes back in time.
    online.there.remove(&1);
    assert!(tournament.follow(&at(START, 3700), PATIENCE, &online).is_none());
    online.there.insert(1);
    // The other one is still playing something else.
    online.playing.insert(2);
    assert!(tournament.follow(&at(START, 3800), PATIENCE, &online).is_none());
    online.playing.clear();
    assert!(tournament.follow(&at(START, 3850), PATIENCE, &online).is_some());
    // They go again, for too long.
    online.there.remove(&1);
    assert!(tournament.follow(&at(START, 3900), PATIENCE, &online).is_none());
    assert!(tournament.follow(&at(START, 4079), PATIENCE, &online).is_none());
    assert_eq!(
        tournament.follow(&at(START, 4080), PATIENCE, &online),
        Some(Vec::new())
    );
    assert!(tournament.awaits(&key(2)) && tournament.awaits(&key(3)));
}

#[test]
fn a_tournament_without_enough_players_comes_back() {
    let mut tournament = opened(Some(START));
    let online = Online {
        there: [1].into(),
        ..Online::default()
    };
    assert_eq!(tournament.enter(key(1), game(1)), Ok(true));
    assert_eq!(
        tournament.follow(&at(START, 0), PATIENCE, &online),
        Some(Vec::new())
    );
    let name = "weekly".parse().expect("a name");
    let state = tournament.state(&name, &key(1), None, &at(START, 0), &online);
    assert_eq!((state.step, state.champion), (TournamentStep::Over, None));
    let later = at("2027-01-09T21:30:00[Europe/Paris]", 1800);
    assert_eq!(tournament.follow(&later, PATIENCE, &online), Some(Vec::new()));
    let state = tournament.state(&name, &key(1), None, &later, &online);
    assert_eq!(
        state.step,
        TournamentStep::Open {
            starts_in: Some(7 * 24 * 3600 - 1800)
        }
    );
    assert!(!state.is_in);
}
