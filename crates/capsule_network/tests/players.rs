//! Players who meet, over the network of this computer only.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use std::{env, fs, process};

use capsule_meeting::LocalMeeting;
use capsule_network::account::{AccountKey, PlayerName};
use capsule_network::exchange::InputFrame;
use capsule_network::fingerprint::Fingerprint;
use capsule_network::friend::Occupation;
use capsule_network::game::{GameLink, GameNews, OthersLost};
use capsule_network::link::{AccountChoice, LinkEnd, LinkEntry, LinkNews, PlayerLink};
use capsule_network::lockstep::{DigestWatch, InputDelay, Lockstep, PlacePlay};
use capsule_network::meeting::MeetingPlace;
use capsule_network::message::{Refusal, SharedData, SignInRefusal, StateDigest};
use capsule_network::party::{MemberNote, PartyState};
use capsule_network::room::RoomPlace;
use iroh::address_lookup::PkarrResolver;
use iroh::endpoint::{ConnectionError, presets};
use iroh::{Endpoint, EndpointId, RelayMode};

/// Longest time anything takes, on a computer that has much else to do.
const PATIENCE: Duration = Duration::from_secs(30);

/// The password of everybody.
const PASSWORD: &str = "a password";
/// How the computers tell each other what they speak.
const PROTOCOL: &[u8] = b"capsule/7";
/// What a computer is told when it does not speak as the game does.
const FAULT: u32 = 3;

/// Where the players of a test meet, and what their computers remember, which goes with it.
struct TestedMeeting {
    served: LocalMeeting,
    folder: PathBuf,
}

impl TestedMeeting {
    fn new() -> Self {
        static OPENED: AtomicU32 = AtomicU32::new(0);
        let number = OPENED.fetch_add(1, Ordering::Relaxed);
        Self {
            served: LocalMeeting::open().expect("a meeting place"),
            folder: env::temp_dir().join(format!("capsule_players_{}_{number}", process::id())),
        }
    }

    fn place(&self) -> MeetingPlace {
        MeetingPlace::new(&[self.served.relay()], &self.served.directory()).expect("a meeting place")
    }
}

impl Drop for TestedMeeting {
    fn drop(&mut self) {
        // Nobody needs it any more, whether it goes or not.
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn name(text: &str) -> PlayerName {
    text.parse().expect("a name")
}

fn key(own: &str, password: &str) -> AccountKey {
    let password = password.parse().expect("a password");
    AccountKey::new(&name(own), &password).expect("a key")
}

fn entry(meeting: MeetingPlace, own: &str, password: &str, is_new: bool) -> LinkEntry {
    LinkEntry {
        meeting,
        server: None,
        account: AccountChoice {
            name: name(own),
            key: key(own, password),
            is_new,
            is_known: false,
        },
        friends: None,
        fingerprint: Fingerprint {
            version: "0.1.0".parse().expect("a label"),
            sources: 1,
            disc: "1a2b3c4d".parse().expect("a label"),
            content: 1,
        },
        occupation: Occupation {
            activity: "party".parse().expect("a label"),
            is_ready: true,
        },
        note: MemberNote::default(),
    }
}

fn open(meeting: &TestedMeeting, own: &str, is_new: bool) -> PlayerLink {
    PlayerLink::open(entry(meeting.place(), own, PASSWORD, is_new)).expect("a link")
}

/// Waits for something that is worth it among what comes.
fn wait<News, Value>(
    mut poll: impl FnMut() -> Option<News>,
    wanted: impl Fn(News) -> Option<Value>,
) -> Value {
    let start = Instant::now();
    loop {
        match poll() {
            Some(news) => {
                if let Some(value) = wanted(news) {
                    return value;
                }
            }
            None => thread::sleep(Duration::from_millis(1)),
        }
        assert!(start.elapsed() < PATIENCE, "nothing has come");
    }
}

fn learn<Value>(link: &PlayerLink, wanted: impl Fn(LinkNews) -> Option<Value>) -> Value {
    wait(|| link.poll(), wanted)
}

fn end(link: &PlayerLink) -> LinkEnd {
    learn(link, |news| match news {
        LinkNews::Ended(end) => Some(end),
        _ => None,
    })
}

fn is_signed_in(link: &PlayerLink) -> PlayerName {
    learn(link, |news| match news {
        LinkNews::SignedIn(name) => Some(name),
        LinkNews::Ended(end) => panic!("{end:?}"),
        _ => None,
    })
}

/// Waits until a player sees something of their party.
fn sees(link: &PlayerLink, wanted: impl Fn(&PartyState) -> bool) {
    learn(link, |news| match news {
        LinkNews::Party(party) => wanted(&party).then_some(()),
        _ => None,
    });
}

/// Two friends, the second one coming into the party of the first one.
fn friends(meeting: &TestedMeeting) -> [PlayerLink; 2] {
    let links = ["Kou", "Mana"].map(|own| open(meeting, own, true));
    links.iter().for_each(|link| {
        is_signed_in(link);
    });
    links[0].befriend(name("Mana"));
    links[1].befriend(name("Kou"));
    learn(&links[1], |news| match news {
        LinkNews::Friends(friends) => friends.first()?.presence.clone(),
        _ => None,
    });
    links[1].join(name("Kou"));
    links
}

/// Two friends who start to play, each one from their own computer.
fn play(meeting: &TestedMeeting) -> ([PlayerLink; 2], [Player; 2]) {
    let links = friends(meeting);
    sees(&links[0], PartyState::is_ready);
    links[0].start();
    let games = links.each_ref().map(|link| {
        learn(link, |news| match news {
            LinkNews::Gathering(game) => Some(game),
            _ => None,
        })
    });
    for game in &games {
        game.bring(SharedData::pack(&vec![7; 100_000]).expect("some data"));
    }
    let hears = |game: &GameLink| game.poll().expect("the others");
    let data = wait(
        || hears(&games[1]),
        |news| match news {
            GameNews::Brought {
                place: RoomPlace::HOST,
                data,
            } => Some(data),
            _ => None,
        },
    );
    assert_eq!(data.unpack().expect("the data").len(), 100_000);
    let trips = games.each_ref().map(|game| {
        wait(
            || hears(game),
            |news| match news {
                GameNews::Starting { trip } => Some(trip),
                _ => None,
            },
        )
    });
    assert_eq!(trips[0], trips[1]);
    (links, games.map(|game| Player::new(game, trips[0])))
}

/// A computer that plays, what it plays being its place and the tick.
struct Player {
    link: GameLink,
    lockstep: Lockstep,
    watch: DigestWatch,
    sum: u64,
    played: Vec<BTreeMap<RoomPlace, PlacePlay>>,
}

impl Player {
    fn new(link: GameLink, trip: Duration) -> Self {
        let others = link.players().iter().map(|player| player.place);
        let others: Vec<_> = others.filter(|place| *place != link.place()).collect();
        Self {
            lockstep: Lockstep::new(link.place(), others, InputDelay::new(trip, 60)),
            link,
            watch: DigestWatch::default(),
            sum: 0,
            played: Vec::new(),
        }
    }

    fn follow(&mut self) {
        loop {
            match self.link.poll() {
                Ok(None) => break,
                Ok(Some(GameNews::Played { place, frames })) => self.lockstep.receive(place, frames),
                Ok(Some(GameNews::Left { place, ticks })) => self.lockstep.leave(place, ticks),
                Ok(Some(GameNews::Compared { place, state })) => {
                    self.watch.hear(place, state).expect("the same");
                }
                Ok(Some(other)) => panic!("{other:?}"),
                Err(OthersLost) => {
                    self.lockstep.leave_others();
                    break;
                }
            }
        }
        while self.lockstep.wants_own() {
            let tick = self.lockstep.tick().to_le_bytes();
            let frame = InputFrame::try_from(tick.to_vec()).expect("a tick");
            self.lockstep.give_own(frame.clone());
            self.link.play(frame);
        }
        let Some(played) = self.lockstep.advance(Instant::now()) else {
            return;
        };
        for (place, play) in &played {
            if let PlacePlay::Frame(frame) = play {
                let value = frame.as_bytes().iter().map(|byte| u64::from(*byte)).sum::<u64>();
                self.sum = self
                    .sum
                    .wrapping_mul(31)
                    .wrapping_add(value + place.index() as u64);
            }
        }
        self.played.push(played);
        let state = StateDigest {
            tick: self.lockstep.tick(),
            digest: self.sum,
        };
        // The ticks go by much faster than those of a game.
        if state.tick.is_multiple_of(50) {
            self.watch.tell(state).expect("the same");
            self.link.compare(state);
        }
    }

    fn is_alone(&self) -> bool {
        let gone = |played: &BTreeMap<_, _>| played.values().filter(|play| **play == PlacePlay::Gone).count();
        self.played
            .last()
            .is_some_and(|played| gone(played) == played.len() - 1)
    }
}

#[test]
fn friends_who_play_together_play_the_same() {
    let meeting = TestedMeeting::new();
    let (links, mut players) = play(&meeting);
    let start = Instant::now();
    while players.iter().any(|player| player.played.len() < 300) {
        players.iter_mut().for_each(Player::follow);
        assert!(start.elapsed() < PATIENCE, "the computers wait for each other");
        thread::sleep(Duration::from_micros(200));
    }
    let [host, mut guest] = players;
    assert_eq!(host.played[..300], guest.played[..300]);
    // The guest goes on alone, after everything the host has played.
    drop(host);
    let start = Instant::now();
    while !guest.is_alone() {
        guest.follow();
        assert!(start.elapsed() < PATIENCE, "the guest still waits");
        thread::sleep(Duration::from_millis(1));
    }
    for _ in 0..200 {
        guest.follow();
    }
    assert!(guest.played.len() > 500);
    // They are still together, and play again.
    drop(guest);
    sees(&links[0], PartyState::is_ready);
    links[0].start();
    for link in &links {
        learn(link, |news| matches!(news, LinkNews::Gathering(_)).then_some(()));
    }
}

#[test]
fn friends_see_what_each_other_show_and_part_when_the_first_one_wants_it() {
    let meeting = TestedMeeting::new();
    let links = friends(&meeting);
    let note = |text: &str| text.parse::<MemberNote>().expect("a note");
    let longest = "a".repeat(MemberNote::LONGEST);
    links[0].show_note(note("a map"));
    links[1].show_note(note(&longest));
    for link in &links {
        sees(link, |party| {
            let notes = party.members.iter().map(|member| member.note.as_str());
            notes.eq(["a map", &longest]) && party.members.iter().all(|member| member.trip.is_some())
        });
    }
    links[0].expel(name("Mana"));
    learn(&links[1], |news| {
        matches!(news, LinkNews::Refused(Refusal::Expelled)).then_some(())
    });
    sees(&links[0], |party| party.members.len() == 1);
    links[1].join(name("Kou"));
    learn(&links[1], |news| {
        matches!(news, LinkNews::Refused(Refusal::Expelled)).then_some(())
    });
    links[0].invite(name("Mana"));
    learn(&links[1], |news| match news {
        LinkNews::Friends(friends) => friends.first()?.has_invited.then_some(()),
        _ => None,
    });
    links[1].join(name("Kou"));
    sees(&links[0], |party| {
        party.members.len() == 2 && party.members[1].note.as_str() == longest
    });
}

#[test]
fn a_game_goes_on_without_the_meeting_place() {
    let meeting = TestedMeeting::new();
    let (links, mut players) = play(&meeting);
    drop(meeting);
    let start = Instant::now();
    while players.iter().any(|player| player.played.len() < 600) {
        players.iter_mut().for_each(Player::follow);
        assert!(start.elapsed() < PATIENCE, "the computers wait for each other");
        thread::sleep(Duration::from_micros(200));
    }
    let [host, mut guest] = players;
    assert_eq!(host.played[..600], guest.played[..600]);
    assert!(!guest.is_alone());
    // The guest is alone once the computer of the host is off, which tells it.
    let [first, _second] = links;
    let start = Instant::now();
    drop((first, host));
    while !guest.is_alone() {
        guest.follow();
        assert!(start.elapsed() < PATIENCE, "the guest still waits");
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn friends_find_each_other_again() {
    let meeting = TestedMeeting::new();
    let folders = ["first", "second"].map(|folder| meeting.folder.join(folder));
    let open = |own: &str, folder: &PathBuf, is_new| {
        let entry = LinkEntry {
            friends: Some(folder.clone()),
            ..entry(meeting.place(), own, PASSWORD, is_new)
        };
        PlayerLink::open(entry).expect("a link")
    };
    let sees_friend = |link: &PlayerLink| {
        learn(link, |news| match news {
            LinkNews::Friends(friends) => friends.first()?.presence.clone().map(drop),
            _ => None,
        });
    };
    let first = open("Kou", &folders[0], true);
    first.befriend(name("Mana"));
    // Nobody has this name yet.
    learn(&first, |news| matches!(news, LinkNews::Refused(_)).then_some(()));
    let second = open("Mana", &folders[1], true);
    is_signed_in(&second);
    first.befriend(name("Mana"));
    learn(&second, |news| match news {
        LinkNews::Friends(friends) => (!friends.is_empty()).then_some(()),
        _ => None,
    });
    second.befriend(name("Kou"));
    sees_friend(&first);
    sees_friend(&second);
    drop(second);
    learn(&first, |news| match news {
        LinkNews::Friends(friends) => friends.first()?.presence.is_none().then_some(()),
        _ => None,
    });
    let second = open("Mana", &folders[1], false);
    sees_friend(&second);
    sees_friend(&first);
    // The other computer of the player finds them too.
    drop(second);
    let second = open("Mana", &meeting.folder.join("third"), false);
    sees_friend(&second);
}

#[test]
fn a_player_is_told_why_they_are_not_online() {
    let meeting = TestedMeeting::new();
    let unknown = end(&open(&meeting, "Kou", false));
    assert!(matches!(
        unknown,
        LinkEnd::TurnedAway(SignInRefusal::UnknownAccount)
    ));
    let first = open(&meeting, "Kou", true);
    is_signed_in(&first);
    let refused = |is_new| {
        let entry = entry(meeting.place(), "KOU", "another password", is_new);
        end(&PlayerLink::open(entry).expect("a link"))
    };
    assert!(matches!(
        refused(true),
        LinkEnd::TurnedAway(SignInRefusal::TakenName)
    ));
    assert!(matches!(
        refused(false),
        LinkEnd::TurnedAway(SignInRefusal::WrongPassword)
    ));
    let second = open(&meeting, "Kou", false);
    is_signed_in(&second);
    let left = end(&first);
    assert!(matches!(left, LinkEnd::TurnedAway(SignInRefusal::UsedElsewhere)));
}

#[test]
fn nobody_answers_where_there_is_no_meeting_place() {
    // No other test is ever given this port.
    let nowhere = "http://127.0.0.1:1";
    let place = MeetingPlace::new(&[nowhere], nowhere).expect("some addresses");
    let link = PlayerLink::open(entry(place, "Kou", PASSWORD, false)).expect("a link");
    assert!(matches!(end(&link), LinkEnd::Unreachable(_)));
}

#[test]
fn a_computer_that_says_what_means_nothing_is_not_listened_to() {
    let meeting = TestedMeeting::new();
    let link = open(&meeting, "Kou", true);
    is_signed_in(&link);
    let player = EndpointId::from_bytes(key("Kou", PASSWORD).public().as_bytes()).expect("a player");
    let relay = meeting.served.relay().parse().expect("an address");
    let directory = meeting.served.directory().parse().expect("an address");
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
    runtime.expect("a runtime").block_on(async {
        let stranger = Endpoint::builder(presets::Minimal)
            .relay_mode(RelayMode::custom([relay]))
            .address_lookup(PkarrResolver::builder(directory))
            .clear_ip_transports()
            .bind()
            .await
            .expect("a stranger");
        // A message that is too long, then one that is none.
        for noise in [vec![u8::MAX; 64], [vec![4, 0, 0, 0], vec![u8::MAX; 4]].concat()] {
            let connection = stranger.connect(player, PROTOCOL).await.expect("the player");
            let (mut sending, _receiving) = connection.open_bi().await.expect("a way");
            sending.write_all(&noise).await.expect("some bytes");
            match connection.closed().await {
                ConnectionError::ApplicationClosed(close) => assert_eq!(close.error_code, FAULT.into()),
                other => panic!("{other}"),
            }
        }
        stranger.close().await;
    });
    // The player is still there for the others.
    let other = open(&meeting, "Mana", true);
    other.befriend(name("Kou"));
    learn(&link, |news| match news {
        LinkNews::Friends(friends) => (!friends.is_empty()).then_some(()),
        _ => None,
    });
}
