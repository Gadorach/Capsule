//! Strangers who meet through a public party, and whose game starts with what each of them has shown.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use capsule_content::modification::{CarriedModification, CarriedReach};
use capsule_rehearsal::game::memory::{list, number, part, word};
use rhai::{Dynamic, Engine, Map};

use super::computer::{Computer, ComputerStart, PATIENCE, REST, starts};
use super::tested_meeting::TestedMeeting;
use super::tested_server::TestedServer;
use crate::activity::{FirstActivity, SessionSetup};
use crate::input::ControlState;
use crate::tested_discs::discs;
use crate::tested_prize::carrying;

/// Seconds of the battles that the server gives, which nobody asks for here.
const BATTLE_SECONDS: u32 = 30;
/// Ticks both players play.
const TICKS: u32 = 100;
/// What each player shows.
const NOTES: [&str; 2] = [
    r#"#{ map: "stage_1", energy: 0.1, teams: [1, 2, ()] }"#,
    r#"#{ banner: "é 日本", level: 12, is_wide: true }"#,
];
/// A mod of the server with nothing but a place to meet and a game that keeps what it is told.
const FILES: [(&str, &str); 6] = [
    ("mod.toml", "id = 'notes'\nname = 'Notes'\nversion = '1.0'"),
    (
        "content/services/notes.toml",
        "screen = 'notes_menu'\nfirst = 'notes_game'\ntext_length = 40\nelsewhere = 'menus'",
    ),
    ("content/screens/notes_menu.toml", ""),
    (
        "content/screens/notes_menu.rhai",
        r#"
        fn start(screen) {
            this.own = screen.arguments;
            this.tick = 0;
            this.said = [];
            this.found = ();
            this.trouble = "";
        }

        // Says something a single time.
        fn says(what) {
            let is_new = !this.said.contains(what);
            if is_new {
                this.said.push(what);
            }
            is_new
        }

        fn update(screen) {
            this.tick += 1;
            let known = screen.network;
            if known == () {
                return;
            }
            if known.step == "signed_out" && this.says("name") {
                screen.sign_up(this.own.name, "a long password");
                screen.tell_party(this.own.note);
            }
            if known.step != "online" {
                return;
            }
            if known.trouble != () {
                this.trouble = known.trouble.reason;
            }
            this.is_public = known.is_public;
            if this.own.is_first {
                this.gathers(screen, known);
            } else {
                this.looks(screen, known);
            }
        }

        fn is_friend(known) {
            !known.friends.is_empty() && known.friends[0].tie == "friend"
        }

        // Makes a friend of whoever comes, sends them away, then plays with them once they are back.
        fn gathers(screen, known) {
            if !known.is_public && this.tick % 100 == 0 {
                screen.show_party(true);
            }
            if known.party.len() == 1 {
                if this.said.contains("away") && this.says("back") {
                    screen.invite(known.friends[0].name);
                }
                return;
            }
            let guest = known.party[1];
            if this.says("friend") {
                screen.befriend(guest.name);
            }
            if is_friend(known) && this.says("away") {
                screen.expel(guest.name);
            } else if this.said.contains("back") && known.is_ready && this.says("start") {
                screen.start_party();
            }
        }

        // Finds the party, and comes back once the player is invited.
        fn looks(screen, known) {
            if known.party.len() > 1 {
                if this.says("friend") {
                    screen.befriend(known.party[0].name);
                }
            } else if this.found == () {
                this.found = if known.parties == () { () } else { known.parties.get(0) };
                if this.found != () {
                    screen.enter_party(this.found.id);
                } else if this.tick % 100 == 0 {
                    screen.ask_parties();
                }
            } else if is_friend(known) && known.friends[0].has_invited && this.says("back") {
                screen.join_party(known.friends[0].name);
            }
        }
        "#,
    ),
    ("content/screens/notes_game.toml", ""),
    (
        "content/screens/notes_game.rhai",
        r#"
        fn start(screen) {
            this.players = screen.arguments.players;
        }

        fn update(screen) {
        }
        "#,
    ),
];

fn value(script: &str) -> Dynamic {
    Engine::new().eval(script).expect("a value")
}

fn files() -> BTreeMap<String, Vec<u8>> {
    let files = FILES.map(|(name, content)| (name.to_owned(), content.as_bytes().to_owned()));
    files.into()
}

/// Turns on the computer of a player who already has the mod of the server.
fn turned_on(start: ComputerStart, place: usize) -> Computer {
    let notes = CarriedModification::new(files(), CarriedReach::Everything);
    let library = carrying(&start.library(), &[Arc::new(notes.expect("a valid mod"))]);
    let arguments: [(_, Dynamic); 3] = [
        ("name".into(), ["Kou", "Mana"][place].into()),
        ("note".into(), value(NOTES[place])),
        ("is_first".into(), (place == 0).into()),
    ];
    let setup = SessionSetup {
        first: FirstActivity::Screen {
            screen: "notes_menu".parse().expect("a valid name"),
            arguments: Map::from(arguments),
        },
        ..start.setup(library)
    };
    start.with_setup(setup)
}

/// The game starts on both computers with what the players have shown, `discs` being those of the players.
fn meet(discs: [&Path; 2]) {
    let meeting = TestedMeeting::new();
    let server = TestedServer::giving("notes", &meeting, BATTLE_SECONDS, &files());
    let mut place = 0..;
    let mut computers =
        starts(discs, server.choice()).map(|start| turned_on(start, place.next().expect("a place")));
    let start = Instant::now();
    while !computers.iter_mut().all(|computer| computer.shared().is_some()) {
        computers.iter_mut().for_each(|computer| computer.run_own(None));
        let memories = computers.each_ref().map(Computer::memory);
        assert!(
            start.elapsed() < PATIENCE,
            "the players do not meet: {memories:#?}"
        );
        thread::sleep(REST);
    }
    let memories = computers.each_ref().map(Computer::memory);
    assert_eq!(part(memories[0], &["is_public"]).as_bool(), Ok(true));
    let found = part(memories[1], &["found"]);
    assert_eq!(
        (word(&found, &["name"]), number(&found, &["players"])),
        ("Kou".to_owned(), 1)
    );
    assert_eq!(
        format!("{:?}", part(&found, &["note"])),
        format!("{:?}", value(NOTES[0]))
    );
    assert_eq!(word(memories[1], &["trouble"]), "expelled");
    for _ in 0..TICKS {
        let digests = computers.each_mut().map(|computer| {
            let side = computer.shared().expect("the shared game");
            let ran = side.run(ControlState::default());
            ran.unwrap_or_else(|end| panic!("{end:?}"));
            side.session().digest()
        });
        assert_eq!(digests[0], digests[1]);
    }
    for computer in &mut computers {
        let players = list(computer.shared().expect("the shared game").memory(), &["players"]);
        let notes = players
            .iter()
            .map(|player| format!("{:?}", part(player, &["note"])));
        assert!(
            notes.eq(NOTES.map(|note| format!("{:?}", value(note)))),
            "{players:?}"
        );
    }
}

#[test]
fn a_game_starts_with_what_each_player_has_shown() {
    let discs = discs();
    for first in &discs {
        // Another edition when there is one.
        let second = discs.iter().find(|second| *second != first).unwrap_or(first);
        meet([first, second]);
    }
}
