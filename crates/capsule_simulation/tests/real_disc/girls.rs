//! The attacks of the girls.

use capsule_content::library::ContentLibrary;
use capsule_simulation::input::UnitCommand;

use crate::duel::Duel;
use crate::support::libraries;

/// Distance at which they shoot instead of striking.
const FAR: f32 = 900.0;
/// Distance at which they strike.
const NEAR: f32 = 250.0;
/// Ticks enough for the longest burst or for all the strikes to end.
const LONG_TICKS: u32 = 300;
/// Ticks between two presses of a player who presses quickly.
const PRESS_PERIOD: u32 = 6;
/// Shots that follow one another after a tap, and as long as the button is held within the time.
const BURSTS: [(&str, u32, u32); 9] = [
    ("pl0300", 5, 5),
    ("pl0301", 3, 3),
    ("pl0302", 3, 3),
    ("pl0303", 3, 3),
    ("pl0304", 5, 5),
    ("pl0305", 1, 4),
    ("pl0306", 1, 3),
    ("pl030a", 1, 4),
    ("pl030b", 5, 5),
];
const SLASHERS: [&str; 4] = ["pl0300", "pl0304", "pl0308", "pl030b"];

fn duel(library: &ContentLibrary, borg: &str, distance: f32) -> Duel {
    Duel::new(library, &borg.parse().expect("a valid name"), distance)
}

fn attack_while(is_pressed: impl Fn(u32) -> bool) -> impl Fn(u32) -> UnitCommand {
    move |tick| UnitCommand {
        attack: is_pressed(tick),
        ..UnitCommand::default()
    }
}

/// Counts the shots of a unit until it stands again or the time is over.
fn shots(library: &ContentLibrary, borg: &str, is_pressed: impl Fn(u32) -> bool) -> u32 {
    let mut duel = duel(library, borg, FAR);
    let mut shots = 0;
    for tick in 0..LONG_TICKS {
        let before = duel.state(duel.fighter).ammunition["shot"].count;
        let command = attack_while(&is_pressed)(tick);
        duel.run(1, |_| command);
        let state = duel.state(duel.fighter);
        if state.ammunition["shot"].count < before {
            shots += 1;
        }
        if tick > 0 && !is_pressed(tick) && state.body.stance == "standing" {
            break;
        }
    }
    shots
}

#[test]
fn their_shots_follow_one_another_by_themselves_or_while_the_button_is_held() {
    for library in libraries() {
        for (borg, tapped, held) in BURSTS {
            assert_eq!(shots(library, borg, |tick| tick == 0), tapped, "{borg}, tapped");
            let shots = shots(library, borg, |_| true);
            assert!(shots >= held, "{borg}, held: {shots}");
        }
    }
}

#[test]
fn their_slashes_follow_one_another_when_the_button_is_pressed_again() {
    for library in libraries() {
        for borg in SLASHERS {
            let mut duel = duel(library, borg, NEAR);
            let mut sequences = Vec::new();
            for tick in 0..LONG_TICKS {
                let command = attack_while(|tick| tick % PRESS_PERIOD == 0)(tick);
                duel.run(1, |_| command);
                let body = &duel.state(duel.fighter).body;
                if body.role != "near" {
                    if sequences.is_empty() { continue } else { break }
                }
                let name = body.sequence.name.as_deref().unwrap_or_default().to_owned();
                // It keeps the sequence of its stance until its first strike starts.
                if name.starts_with("near") && sequences.last() != Some(&name) {
                    sequences.push(name);
                }
            }
            assert_eq!(sequences, ["near_0", "near_1", "near_2", "near_3"], "{borg}");
        }
    }
}
