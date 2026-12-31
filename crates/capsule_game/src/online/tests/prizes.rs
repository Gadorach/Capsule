//! A game where only one of the players has the borg that a mod in memory gives.

use std::path::Path;
use std::slice;

use capsule_rehearsal::game::memory::word;
use capsule_screen::input::ScreenButton;
use capsule_screen::saved::SavedData;
use rhai::{Dynamic, Engine};

use super::computer::{Computer, SharedSide, starts};
use super::pilot::{Hand, NAMES, go_through_menus, meet};
use super::same_game::{FORCES, plays};
use super::tested_meeting::TestedMeeting;
use super::tested_server::TestedServer;
use crate::activity::SessionSetup;
use crate::input::ControlState;
use crate::tested_discs::discs;
use crate::tested_prize::{PRIZE, carrying, prize};

const BATTLE: &str = "online_battle";
/// Ticks after which the players keep the first force they have.
const CHOICE_TICKS: u32 = 150;
/// Seconds of the battles that count for the server, which nobody plays here.
const BATTLE_SECONDS: u32 = 30;
/// Ticks of the battle that are looked at, and those the players take at most to come to it.
const FIGHT: u32 = 3_000;
const LONGEST: u32 = 12_000;
/// The campaign of the player who has the prize, which leads the only force.
const OWNER: &str = r#"#{
    name: "A",
    owned: [
        #{ number: 1, borg: "pl0000", colour: "normal", level: 2, experience: 40, is_new: false },
        #{ number: 2, borg: "prize_borg", colour: "normal", level: 4, experience: 170, is_new: false },
    ],
    stored: [],
    crystals: [],
    next_number: 3,
    prizes: ["prize_borg"],
    forces: [#{ name: "A", units: [2, 1] }],
    force: 0,
}"#;

/// The player of the first computer has the prize, whose files come from the server.
fn computers(discs: [&Path; 2], server: &TestedServer) -> [Computer; 2] {
    let [first, second] = starts(discs, server.choice());
    let campaign: Dynamic = Engine::new().eval(OWNER).expect("a valid value");
    let saved = SavedData::default();
    saved.set("campaign".to_owned(), campaign);
    let setup = SessionSetup {
        saved: saved.into(),
        ..first.setup(carrying(&first.library(), &[prize()]))
    };
    let mut first = first.with_setup(setup);
    let own = slice::from_mut(&mut first);
    go_through_menus(own, |own| word(own[0].memory(), &["page"]) == "lobby");
    server.give_prize(NAMES[0].parse().expect("a name"));
    go_through_menus(own, |own| own[0].prizes() == [prize()]);
    [first, second.turned_on()]
}

/// What a player does where the forces are chosen, some ticks after it has opened.
fn prepares(tick: u32) -> ControlState {
    let mut state = ControlState::default();
    let button = (tick == CHOICE_TICKS).then_some(ScreenButton::Confirm);
    state.buttons.extend(button);
    state
}

/// The borgs that fight on a computer.
fn fighters(side: &SharedSide) -> Vec<String> {
    let battle = side.session().battle().expect("a battle").battle();
    let units = battle.units().map(|(_, unit)| unit.first_borg().borg.to_string());
    units.collect()
}

fn play(discs: [&Path; 2]) {
    let meeting = TestedMeeting::new();
    let server = TestedServer::new("prizes", &meeting, BATTLE_SECONDS);
    let mut computers = computers(discs, &server);
    meet(&mut computers);
    // Whoever has not won it does not have it anywhere else.
    assert!(computers[1].prizes().is_empty());
    let mut hands = [Hand::new(3), Hand::new(4)];
    let (mut prepared, mut fought) = (0, 0);
    for tick in 0..LONGEST {
        let sides = computers
            .each_mut()
            .map(|computer| computer.shared().expect("the shared game"));
        for (place, (side, hand)) in sides.into_iter().zip(&mut hands).enumerate() {
            let state = match side.screen().as_str() {
                FORCES => prepares(prepared),
                BATTLE => hand.fights(),
                _ => plays(side, place, hand, tick),
            };
            if let Err(end) = side.run(state) {
                panic!("tick {tick} on {}: {end:?}", side.screen());
            }
        }
        let [first, second] = computers
            .each_mut()
            .map(|computer| &*computer.shared().expect("the shared game"));
        assert_eq!(
            first.session().digest(),
            second.session().digest(),
            "tick {tick} on {}",
            first.screen()
        );
        match first.screen().as_str() {
            FORCES => prepared += 1,
            BATTLE => {
                if fought == 0 {
                    for side in [first, second] {
                        assert!(fighters(side).contains(&PRIZE.to_owned()), "{:?}", fighters(side));
                        assert!(
                            side.session()
                                .library()
                                .added_borgs()
                                .any(|borg| borg.as_str() == PRIZE)
                        );
                    }
                }
                fought += 1;
            }
            _ => {}
        }
        if fought == FIGHT {
            return;
        }
    }
    panic!("the players do not fight, after {prepared} ticks in the menus and {fought} in the battle");
}

#[test]
fn a_borg_that_one_player_has_fights_on_both_computers() {
    let discs = discs();
    for first in &discs {
        // Another edition when there is one.
        let second = discs.iter().find(|second| *second != first).unwrap_or(first);
        play([first, second]);
    }
}
