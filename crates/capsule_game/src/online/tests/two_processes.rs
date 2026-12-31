//! The same game on two computers, each one in its own process.

use std::env;
use std::process::Command;
use std::time::{Duration, Instant};

use super::computer::{Computer, ComputerStart, VERSUS, starts};
use super::pilot::{Hand, Part};
use super::same_game::plays;
use super::tested_meeting::TestedMeeting;
use crate::settings::OnlineSettings;
use crate::tested_discs::discs;

/// Tells the other process where the players meet: the address of the relay, then the one of the directory.
const ROOM_VARIABLE: &str = "CAPSULE_TEST_ROOM";
/// Position of the disc the other process plays with.
const DISC_VARIABLE: &str = "CAPSULE_TEST_ROOM_DISC";
/// The game that leads to the campaign.
const CAMPAIGN: &str = "story";
/// Ticks both of them play.
const TICKS: u32 = 5_000;
/// Longest time the other process needs to come, on a computer that does much else.
const PATIENCE: Duration = Duration::from_secs(600);

/// Goes through the menus until the game is there.
fn arrives(computer: &mut Computer, part: Part) {
    let start = Instant::now();
    for tick in 0.. {
        computer.acts(part, tick);
        if computer.shared().is_some() {
            return;
        }
        assert!(start.elapsed() < PATIENCE, "{:#?}", computer.memory());
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Plays, the states of the computers being compared from time to time, up to the battle at least.
fn goes_on(computer: &mut Computer, place: usize) {
    let side = computer.shared().expect("the shared game");
    let mut hand = Hand::new(place as u64);
    let mut has_fought = false;
    for tick in 0..TICKS {
        let state = plays(side, place, &mut hand, tick);
        side.run(state)
            .unwrap_or_else(|end| panic!("tick {tick} on {}: {end:?}", side.screen()));
        has_fought |= side.session().battle().is_some();
    }
    assert!(has_fought, "a battle before {}", side.screen());
}

/// What the other process is told.
fn room(choice: &OnlineSettings) -> String {
    let relays = choice.relays.iter().flatten();
    let places: Vec<_> = relays.chain(&choice.directory).map(String::as_str).collect();
    places.join(" ")
}

fn play_with_another_process(game: &str) {
    for (position, disc) in discs().iter().enumerate() {
        let meeting = TestedMeeting::new();
        let choice = meeting.choice();
        let [start, _] = starts([disc; 2], choice);
        let mut computer = ComputerStart { game, ..start }.turned_on();
        let other = Command::new(env::current_exe().expect("this program"))
            .args([
                "--exact",
                "online::tests::two_processes::the_other_player",
                "--ignored",
            ])
            .env(ROOM_VARIABLE, room(choice))
            .env(DISC_VARIABLE, position.to_string())
            .spawn();
        let mut other = other.expect("the other process");
        arrives(&mut computer, Part::new(0));
        goes_on(&mut computer, 0);
        let status = other.wait().expect("the end of the other process");
        assert!(status.success(), "{status}");
    }
}

#[test]
fn two_processes_play_the_same_versus() {
    play_with_another_process(VERSUS);
}

#[test]
fn two_processes_play_the_same_campaign() {
    play_with_another_process(CAMPAIGN);
}

#[test]
#[ignore = "is the other player of the tests above"]
fn the_other_player() {
    let Ok(room) = env::var(ROOM_VARIABLE) else {
        return;
    };
    let room: Vec<_> = room.split(' ').collect();
    let [relay, directory] = room[..] else {
        panic!("two addresses among {room:?}");
    };
    let choice = OnlineSettings {
        relays: Some(vec![relay.to_owned()]),
        directory: Some(directory.to_owned()),
        server: None,
    };
    let position: usize = env::var(DISC_VARIABLE)
        .expect("a disc")
        .parse()
        .expect("its position");
    let discs = discs();
    let [_, start] = starts([&discs[position]; 2], &choice);
    let mut computer = start.turned_on();
    arrives(&mut computer, Part::new(1));
    goes_on(&mut computer, 1);
}
