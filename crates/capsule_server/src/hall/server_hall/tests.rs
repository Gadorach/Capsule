use std::fs;

use capsule_network::fingerprint::Fingerprint;
use capsule_network::friend::FriendBook;
use capsule_network::message::SignInRefusal;
use capsule_network::service::{
    Contest, ContestKind, ContestOutcome, ContestReport, ServerRefusal, ServerSignIn, Standing,
    TournamentState, TournamentStep, Verdict,
};

use super::*;
use crate::hall::OrderError;
use crate::prize::PrizeShelf;

/// A server whose players are told by their numbers.
struct Hall {
    hall: ServerHall,
    now: u64,
}

fn key(player: u8) -> PublicKey {
    PublicKey::new([player; PublicKey::BYTES])
}

fn name(text: &str) -> PlayerName {
    text.parse().expect("a name")
}

fn game(sources: u32) -> Box<Fingerprint> {
    Box::new(Fingerprint {
        version: "1.0".parse().expect("a label"),
        sources,
        disc: "disc".parse().expect("a label"),
        content: 0,
    })
}

fn express() -> TournamentName {
    "express".parse().expect("a name")
}

/// What the usual tournament is with two players and a prize.
fn duel() -> TournamentPlan {
    let mut plan: TournamentPlan = toml::from_str(TournamentPlan::USUAL).expect("a tournament");
    plan.size = 2;
    plan.least = 2;
    plan.prize = Some("star".to_owned());
    plan
}

fn given(test: &str) -> GivenMods {
    let folder = std::env::temp_dir().join(format!("capsule_hall_{test}_{}", std::process::id()));
    let shelf = |kind: &str, id: &str| {
        let own = folder.join(kind).join(id);
        fs::create_dir_all(&own).expect("a folder");
        fs::write(own.join("mod.toml"), format!("id = '{id}'\nname = 'Star'\n")).expect("a file");
        PrizeShelf::read(&folder.join(kind)).expect("a mod")
    };
    let given = GivenMods {
        prizes: shelf("prizes", "star"),
        gifts: shelf("gifts", "comet"),
    };
    fs::remove_dir_all(folder).expect("the folder of the test");
    given
}

impl Hall {
    fn open(test: &str, plans: BTreeMap<TournamentName, TournamentPlan>) -> Self {
        let settings = toml::from_str(ServerSettings::USUAL).expect("the usual settings");
        let store = ServerStore::in_memory().expect("a store");
        let hall = ServerHall::open(settings, store, given(test), plans, &moment(0));
        Self {
            hall: hall.expect("a hall"),
            now: 0,
        }
    }

    fn enter(&mut self, player: u8, sign_in: ServerSignIn) -> Option<SignInRefusal> {
        let moment = moment(self.now);
        self.hall.enter(key(player), sign_in, &moment).expect("a store")
    }

    /// Lets some new players in, who are named by their numbers.
    fn fill(&mut self, players: impl IntoIterator<Item = u8>) {
        for player in players {
            assert_eq!(self.enter(player, new(&format!("Player {player}"))), None);
        }
        self.hall.take_letters();
    }

    fn ask(&mut self, player: u8, request: PlayerRequest) {
        let moment = moment(self.now);
        assert!(self.hall.hear(key(player), request, &moment).expect("a store"));
        self.hall.follow_time(&moment).expect("a store");
    }

    fn wait(&mut self, seconds: u64) {
        self.now += seconds;
        self.hall.follow_time(&moment(self.now)).expect("a store");
    }

    /// What a player has been told, everything else being forgotten.
    fn told(&mut self, player: u8) -> Vec<ServerMessage> {
        let letters = self.hall.letters.extract_if(.., |(to, _)| *to == key(player));
        letters.map(|(_, message)| message).collect()
    }

    fn contest(&mut self, player: u8) -> Contest {
        let told = self.told(player);
        let mut contests = told.into_iter().filter_map(|message| match message {
            ServerMessage::Meet(contest) => Some(*contest),
            _ => None,
        });
        contests.next_back().expect("somebody to meet")
    }

    fn verdict(&mut self, player: u8) -> Verdict {
        let told = self.told(player);
        let mut verdicts = told.into_iter().filter_map(|message| match message {
            ServerMessage::Judged(verdict) => Some(*verdict),
            _ => None,
        });
        verdicts.next_back().expect("the end of a contest")
    }

    fn tournament(&mut self, player: u8) -> TournamentState {
        let states = self.hall.tournaments_of(&key(player), &moment(self.now));
        states.into_iter().next().expect("a tournament")
    }

    /// Plays a contest that the first player wins.
    fn play(&mut self, winner: u8, loser: u8, number: ContestNumber) {
        for player in [winner, loser] {
            self.ask(player, PlayerRequest::Come(number));
            self.ask(player, PlayerRequest::Start(number));
        }
        self.wait(100);
        let report = ContestReport::Won;
        self.ask(winner, PlayerRequest::Report { number, report });
        let report = ContestReport::Lost;
        self.ask(loser, PlayerRequest::Report { number, report });
    }
}

fn moment(now: u64) -> Moment {
    let start: jiff::ZonedDateTime = "2027-01-01T12:00:00[Europe/Paris]".parse().expect("a moment");
    let now = Duration::from_secs(now);
    Moment {
        now,
        clock: start.checked_add(now).expect("a later moment"),
    }
}

fn sign_in(player: &str, is_new: bool, is_known: bool) -> ServerSignIn {
    ServerSignIn {
        name: name(player),
        is_new,
        is_known,
        friends: None,
    }
}

fn new(player: &str) -> ServerSignIn {
    sign_in(player, true, false)
}

#[test]
fn a_name_is_the_one_of_a_single_player_for_ever() {
    let mut hall = Hall::open("names", BTreeMap::new());
    assert_eq!(
        hall.enter(1, sign_in("Kou", false, false)),
        Some(SignInRefusal::UnknownAccount)
    );
    assert_eq!(hall.enter(1, new("Kou")), None);
    assert!(matches!(hall.told(1)[..], [ServerMessage::Welcome(_)]));
    // Another password, or somebody else who wants the same name.
    assert_eq!(
        hall.enter(2, sign_in("KOU", false, false)),
        Some(SignInRefusal::WrongPassword)
    );
    assert_eq!(hall.enter(2, new("kou")), Some(SignInRefusal::TakenName));
    assert_eq!(
        hall.enter(2, sign_in("kou", false, true)),
        Some(SignInRefusal::TakenName)
    );
    // The same one on another computer.
    assert_eq!(hall.enter(1, sign_in("kou", false, false)), None);
    // A computer that has used the account before the server was there.
    assert_eq!(hall.enter(3, sign_in("Mana", false, true)), None);
    let Some(ServerMessage::Welcome(welcome)) = hall.told(3).pop() else {
        panic!("no welcome");
    };
    assert_eq!((welcome.name, welcome.standing.points), (name("Mana"), 1000));
    assert_eq!(hall.hall.present().count(), 2);
    hall.ask(3, PlayerRequest::Find(name("KOU")));
    let found = ServerMessage::Found {
        name: name("KOU"),
        key: Some(key(1)),
    };
    assert_eq!(hall.told(3), [found]);
    // The owner of the server frees a name.
    hall.hall.release(&name("Kou")).expect("a player");
    let last = hall.told(1).pop();
    assert_eq!(
        last,
        Some(ServerMessage::TurnedAway(SignInRefusal::UnknownAccount))
    );
    assert_eq!(hall.enter(2, new("kou")), None);
    assert!(matches!(
        hall.hall.release(&name("Kakeru")),
        Err(OrderError::UnknownPlayer { .. })
    ));
}

#[test]
fn accounts_are_not_made_by_hundreds() {
    let mut hall = Hall::open("crowd", BTreeMap::new());
    let refused = (1..=100).find(|player| hall.enter(*player, new(&format!("Player {player}"))).is_some());
    let refused = refused.expect("a limit");
    assert_eq!(hall.enter(refused, new("Late")), Some(SignInRefusal::Crowded));
    // Those who have an account still come.
    assert_eq!(hall.enter(1, sign_in("Player 1", false, false)), None);
    hall.wait(60);
    assert_eq!(hall.enter(refused, new("Late")), None);
}

#[test]
fn the_friends_follow_the_account() {
    use capsule_network::friend::{FriendEntry, FriendTie};

    let mut hall = Hall::open("friends", BTreeMap::new());
    let book = |player: &str| {
        let mut book = FriendBook::default();
        book.write(FriendEntry {
            key: key(9),
            name: name(player),
            tie: FriendTie::Friend,
            vow: None,
        });
        book
    };
    let friends = |hall: &mut Hall, sign_in: ServerSignIn| {
        assert_eq!(hall.enter(1, sign_in), None);
        match hall.told(1).pop() {
            Some(ServerMessage::Welcome(welcome)) => welcome.friends,
            _ => panic!("no welcome"),
        }
    };
    // What the computer remembers is taken the first time.
    let first = ServerSignIn {
        friends: Some(book("Shou")),
        ..new("Kou")
    };
    assert_eq!(friends(&mut hall, first), book("Shou"));
    hall.ask(1, PlayerRequest::KeepFriends(book("Orochi")));
    let other_computer = sign_in("Kou", false, false);
    assert_eq!(friends(&mut hall, other_computer), book("Orochi"));
}

#[test]
fn two_players_who_look_for_somebody_meet() {
    let mut hall = Hall::open("ranked", BTreeMap::new());
    hall.fill(1..=4);
    hall.ask(1, PlayerRequest::Seek(game(1)));
    assert_eq!(hall.told(1), [ServerMessage::Seeking(true)]);
    // This one has another version of the game.
    hall.ask(2, PlayerRequest::Seek(game(2)));
    // This one stops.
    hall.ask(3, PlayerRequest::Seek(game(2)));
    let contest = hall.contest(3);
    assert!(!contest.is_host);
    assert_eq!(contest.opponent.name, name("Player 2"));
    hall.ask(3, PlayerRequest::Seek(game(2)));
    assert_eq!(
        hall.told(3),
        [ServerMessage::Refused(ServerRefusal::AlreadyPlaying)]
    );
    let report = ContestReport::GivenUp;
    let number = contest.number;
    hall.ask(3, PlayerRequest::Report { number, report });
    assert_eq!(hall.verdict(2).outcome, ContestOutcome::Won);

    hall.ask(4, PlayerRequest::Seek(game(1)));
    let (first, second) = (hall.contest(1), hall.contest(4));
    assert_eq!(first.number, second.number);
    assert!(first.is_host && !second.is_host);
    assert_eq!((first.kind, first.rules.energy), (ContestKind::Ranked, 2000));
    hall.play(4, 1, first.number);
    let (won, lost) = (hall.verdict(4), hall.verdict(1));
    assert_eq!((won.outcome, won.change), (ContestOutcome::Won, 16));
    assert_eq!((lost.outcome, lost.change), (ContestOutcome::Lost, -16));
    assert_eq!(
        won.standing,
        Standing {
            rank: Some(1),
            points: 1016,
            wins: 1,
            losses: 0,
            draws: 0
        }
    );

    hall.ask(1, PlayerRequest::Rank);
    let Some(ServerMessage::Ranking { players, own }) = hall.told(1).pop() else {
        panic!("no ranking");
    };
    let points: Vec<_> = players.iter().map(|player| player.standing.points).collect();
    assert_eq!(points, [1016, 1016, 984, 984]);
    assert_eq!((own.rank, own.losses), (Some(3), 1));
}

#[test]
fn nothing_that_counts_starts_before_a_maintenance() {
    let mut hall = Hall::open("maintenance", BTreeMap::new());
    hall.fill([1, 2]);
    hall.ask(1, PlayerRequest::Seek(game(1)));
    hall.told(1);
    hall.hall.plan_maintenance(Some(2), &moment(hall.now));
    assert_eq!(
        hall.told(1),
        [
            ServerMessage::Seeking(false),
            ServerMessage::Maintenance(Some(120))
        ]
    );
    assert_eq!(hall.told(2).last(), Some(&ServerMessage::Maintenance(Some(120))));
    hall.ask(2, PlayerRequest::Seek(game(1)));
    assert_eq!(hall.told(2), [ServerMessage::Refused(ServerRefusal::Maintenance)]);
    // Whoever comes later knows it too.
    hall.wait(30);
    assert_eq!(hall.enter(3, new("Player 3")), None);
    assert_eq!(hall.told(3).last(), Some(&ServerMessage::Maintenance(Some(90))));
    hall.hall.plan_maintenance(None, &moment(hall.now));
    assert_eq!(hall.told(3), [ServerMessage::Maintenance(None)]);
    hall.ask(2, PlayerRequest::Seek(game(1)));
    assert!(hall.told(2).contains(&ServerMessage::Seeking(true)));
}

#[test]
fn whoever_does_not_come_to_a_ranked_battle_loses_it() {
    let mut hall = Hall::open("absent", BTreeMap::new());
    hall.fill(1..=2);
    for player in 1..=2 {
        hall.ask(player, PlayerRequest::Seek(game(1)));
    }
    let number = hall.contest(1).number;
    hall.ask(1, PlayerRequest::Come(number));
    hall.hall.leave(&key(2)).expect("a store");
    hall.wait(10);
    // Whoever comes back learns whom they have to meet.
    assert_eq!(hall.enter(2, sign_in("Player 2", false, false)), None);
    let again = hall.contest(2);
    assert_eq!((again.number, again.patience), (number, 50));
    hall.hall.leave(&key(2)).expect("a store");
    hall.wait(49);
    assert!(hall.told(1).is_empty());
    hall.wait(1);
    assert_eq!(hall.verdict(1).outcome, ContestOutcome::Won);
    // Nobody can change it afterwards, and whoever has not heard it is told again.
    let report = ContestReport::Lost;
    hall.ask(1, PlayerRequest::Report { number, report });
    assert_eq!(hall.verdict(1).outcome, ContestOutcome::Won);
    // A contest of the server before it started again.
    let number = ContestNumber(99);
    hall.ask(1, PlayerRequest::Report { number, report });
    assert_eq!(hall.told(1), [ServerMessage::Forgotten(number)]);
}

#[test]
fn the_winner_of_a_tournament_has_its_prize() {
    let mut hall = Hall::open("prize", [(express(), duel())].into());
    hall.fill(1..=3);
    let enter = || PlayerRequest::Enter {
        name: express(),
        fingerprint: game(1),
    };
    hall.ask(1, enter());
    assert!(matches!(&hall.told(2)[..], [ServerMessage::Tournaments(states)] if !states[0].is_in));
    assert_eq!(hall.tournament(1).prize.expect("a prize")["en"], "Star");
    hall.ask(2, enter());
    hall.wait(1);
    let contest = hall.contest(2);
    assert_eq!(
        contest.kind,
        ContestKind::Tournament {
            name: express(),
            left: 2
        }
    );
    // Those who have a match do not look for anybody else.
    hall.ask(1, PlayerRequest::Seek(game(1)));
    assert_eq!(
        hall.told(1).pop(),
        Some(ServerMessage::Refused(ServerRefusal::AlreadyPlaying))
    );
    hall.play(2, 1, contest.number);
    hall.wait(1);
    let state = hall.tournament(3);
    assert_eq!(
        (state.step, state.champion),
        (TournamentStep::Over, Some(name("Player 2")))
    );
    let told = hall.told(2);
    let prizes = told.iter().find_map(|message| match message {
        ServerMessage::Prizes(prizes) => Some(prizes),
        _ => None,
    });
    let digest = prizes.expect("a prize")[0].digest;
    // The battle does not count for the ranking.
    assert_eq!(hall.hall.accounts[&key(2)].points, 1000);

    // Only the winner has the files, and those who play with them.
    let request = PrizeRequest {
        digest,
        owner: Some(key(2)),
    };
    assert!(hall.hall.prize(&key(2), &request).is_some());
    assert!(hall.hall.prize(&key(1), &request).is_none());
    assert!(
        hall.hall
            .prize(
                &key(1),
                &PrizeRequest {
                    owner: Some(key(1)),
                    ..request
                }
            )
            .is_none()
    );
    let as_gift = PrizeRequest {
        owner: None,
        ..request
    };
    assert!(hall.hall.prize(&key(2), &as_gift).is_none());
    hall.ask(2, PlayerRequest::Lend(vec![key(1)]));
    assert!(hall.hall.prize(&key(1), &request).is_some());
    hall.hall.leave(&key(2)).expect("a store");
    assert!(hall.hall.prize(&key(1), &request).is_none());

    // The owner of the server gives it to somebody and takes it back.
    hall.hall.give("star", &name("player 3")).expect("a prize");
    assert!(matches!(&hall.told(3)[..], [.., ServerMessage::Prizes(prizes)] if prizes.len() == 1));
    hall.hall.take("star", &name("Player 3")).expect("a prize");
    assert!(matches!(&hall.told(3)[..], [ServerMessage::Prizes(prizes)] if prizes.is_empty()));
    assert!(matches!(
        hall.hall.take("star", &name("Player 3")),
        Err(OrderError::UnknownPrize { .. })
    ));
    assert!(matches!(
        hall.hall.give("moon", &name("Player 3")),
        Err(OrderError::UnknownPrize { .. })
    ));
}

#[test]
fn a_player_who_asks_too_much_is_not_listened_to() {
    let mut hall = Hall::open("talk", BTreeMap::new());
    hall.fill(1..=1);
    let asks = (0..1000).take_while(|_| {
        let heard = hall.hall.hear(key(1), PlayerRequest::Rank, &moment(0));
        heard.expect("a store")
    });
    assert!(asks.count() < 100);
    assert!(
        !hall
            .hall
            .hear(key(2), PlayerRequest::Rank, &moment(0))
            .expect("a store")
    );
}
