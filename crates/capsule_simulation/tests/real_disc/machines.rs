//! The attacks of the machines.

use std::collections::BTreeSet;

use capsule_content::library::ContentLibrary;
use capsule_simulation::input::UnitCommand;

use crate::duel::Duel;
use crate::support::libraries;

/// Distance at which they shoot instead of striking.
const FAR: f32 = 1800.0;
/// Ticks enough for the longest charge.
const CHARGE_TICKS: u32 = 240;
/// Ticks enough for the longest attack.
const LONG_TICKS: u32 = 600;

/// How a player attacks.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Press {
    /// The attack button is pressed once.
    Shot,
    /// The special button is pressed once.
    Special,
    /// The attack button is let go after a long time.
    ChargedShot,
    /// The special button is let go after a long time.
    ChargedSpecial,
}

/// The first sequence of an attack, by the name of the borg and by the button.
const ATTACKS: [(&str, Press, &str); 31] = [
    ("pl0600", Press::Special, "special_0"),
    ("pl0601", Press::Special, "special_0"),
    ("pl0602", Press::Shot, "shot_0"),
    ("pl0604", Press::ChargedShot, "special_1"),
    ("pl0604_as_pl0605", Press::Shot, "shot_0"),
    ("pl0604_as_pl0605", Press::ChargedShot, "shot_1"),
    ("pl0608", Press::Special, "special_0"),
    ("pl0609", Press::Special, "special_0"),
    ("pl0609", Press::ChargedSpecial, "special_2"),
    ("pl0610", Press::ChargedShot, "near_0"),
    ("pl0610_as_pl0611", Press::Shot, "shot_0"),
    ("pl0610_as_pl0611", Press::ChargedShot, "shot_1"),
    ("pl0610_as_pl0612", Press::Shot, "shot_1"),
    ("pl0610_as_pl0612", Press::ChargedShot, "shot_0"),
    ("pl0613", Press::ChargedShot, "special_2"),
    ("pl0615", Press::ChargedShot, "special_2"),
    ("pl0616", Press::Special, "special_0"),
    ("pl0617", Press::Special, "special_0"),
    ("pl0618", Press::Special, "special_1"),
    ("pl0619", Press::Shot, "shot_0"),
    ("pl0619", Press::Special, "shot_1"),
    ("pl061a", Press::Special, "special_1"),
    ("pl061d", Press::Special, "special_0"),
    ("pl061e", Press::Special, "near_0"),
    ("pl061f", Press::Shot, "shot_0"),
    ("pl061f", Press::Special, "shot_1"),
    ("pl0620", Press::Shot, "shot_1"),
    ("pl0620", Press::Special, "shot_0"),
    ("pl0627", Press::Special, "special_2"),
    ("pl062a", Press::ChargedShot, "special_3"),
    ("pl062a", Press::ChargedSpecial, "special_2"),
];

/// Borgs that shoot with the arm on the side of the target, and the first sequences of both arms.
const TWO_ARMED: [&str; 4] = ["pl0601", "pl0609", "pl0617", "pl061d"];

fn duel(library: &ContentLibrary, borg: &str) -> Duel {
    Duel::new(library, &borg.parse().expect("a valid name"), FAR)
}

fn command(press: Press, tick: u32) -> UnitCommand {
    let is_charged = tick < CHARGE_TICKS;
    UnitCommand {
        attack: press == Press::Shot && tick == 0 || press == Press::ChargedShot && is_charged,
        special: press == Press::Special && tick == 0 || press == Press::ChargedSpecial && is_charged,
        ..UnitCommand::default()
    }
}

fn role(press: Press) -> &'static str {
    match press {
        Press::Shot => "shot",
        Press::Special => "special",
        Press::ChargedShot => "shot_charged",
        Press::ChargedSpecial => "special_charged",
    }
}

/// The sequences of an attack until it is over.
fn sequences(duel: &mut Duel, press: Press) -> Vec<String> {
    let mut sequences = Vec::new();
    for tick in 0..CHARGE_TICKS + LONG_TICKS {
        duel.run(1, |_| command(press, tick));
        let state = duel.state(duel.fighter);
        let layers = std::iter::once(&state.body).chain(&state.upper);
        let Some(layer) = layers
            .into_iter()
            .find(|layer| layer.role.starts_with(role(press)))
        else {
            if sequences.is_empty() { continue } else { break }
        };
        let name = layer.sequence.name.as_deref().unwrap_or_default();
        if !name.is_empty() && sequences.last().is_none_or(|last| last != name) {
            sequences.push(name.to_owned());
        }
    }
    sequences
}

#[test]
fn every_power_of_the_machines_plays_its_sequence() {
    for library in libraries() {
        let mut wrong = Vec::new();
        for (borg, press, expected) in ATTACKS {
            let played = sequences(&mut duel(library, borg), press);
            if played.first().is_none_or(|first| first != expected) {
                wrong.push(format!("{borg} {press:?}: {played:?} instead of {expected}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}

#[test]
fn a_strong_shot_throws_back_the_unit_that_is_in_the_air() {
    const JUMP_TICKS: u32 = 20;
    const SHOT_TICK: u32 = 26;
    /// How much farther or nearer than expected a unit can go.
    const LEEWAY: f32 = 15.0;
    /// How far each of them goes back, on the ground then in the air.
    const THROWN: [(&str, f32, f32); 2] = [("pl0601", 27.5, 874.3), ("pl0618", 16.4, 820.0)];
    for library in libraries() {
        for (borg, on_ground, in_air) in THROWN {
            for (jump_ticks, shot_tick, expected) in [(0, 0, on_ground), (JUMP_TICKS, SHOT_TICK, in_air)] {
                let mut duel = duel(library, borg);
                let start = duel.state(duel.fighter).position;
                let ahead = duel.state(duel.fighter).facing.vector();
                let mut farthest: f32 = 0.0;
                for tick in 0..LONG_TICKS {
                    duel.run(1, |_| UnitCommand {
                        jump: tick < jump_ticks,
                        special: tick == shot_tick,
                        ..UnitCommand::default()
                    });
                    let way = duel.state(duel.fighter).position - start;
                    farthest = farthest.max(-way.dot(ahead));
                }
                assert!(
                    (farthest - expected).abs() < LEEWAY,
                    "{borg} goes back by {farthest}"
                );
            }
        }
    }
}

#[test]
fn a_tank_whose_shot_raises_it_does_not_leave_the_place_it_shoots_from() {
    /// Farther than what is left of its speed once nothing raises it takes it.
    const LONGEST_SLIDE: f32 = 30.0;
    for library in libraries() {
        let mut duel = duel(library, "pl0604");
        let start = duel.state(duel.fighter).position;
        let mut highest_speed: f32 = 0.0;
        for tick in 0..CHARGE_TICKS + LONG_TICKS {
            duel.run(1, |_| command(Press::ChargedShot, tick));
            let state = duel.state(duel.fighter);
            highest_speed = highest_speed.max(state.vertical_speed);
            let gap = state.position.distance(start);
            assert!(gap < LONGEST_SLIDE, "{gap}");
        }
        assert!(highest_speed > 0.0);
    }
}

#[test]
fn only_its_weight_brings_down_a_unit_that_rises_as_it_shoots() {
    let press = Press::ChargedShot;
    // How far each of them rises at least from the ground, and whether it only does once its shot leaves.
    for (borg, least, waits) in [
        ("pl0615", 100.0, true),
        ("pl0629", 100.0, true),
        ("pl0613", 50.0, false),
    ] {
        for library in libraries() {
            let weight = library.borgs[&borg.parse().expect("a valid name")]
                .movement
                .gravity
                .falling;
            let mut duel = duel(library, borg);
            duel.run(CHARGE_TICKS, |tick| command(press, tick));
            let ground = duel.state(duel.fighter).position.y;
            let mut speed: f32 = 0.0;
            let mut highest = ground;
            for tick in 0..LONG_TICKS {
                duel.run(1, |_| command(press, CHARGE_TICKS + tick));
                let state = duel.state(duel.fighter);
                if !state.body.role.starts_with(role(press)) {
                    if tick == 0 { continue } else { break }
                }
                if waits && highest == ground && duel.battle.projectiles().is_empty() {
                    assert!(state.position.y - ground < 1.0, "{borg} rises before it shoots");
                }
                assert!(
                    speed <= 0.0 || state.vertical_speed > speed + weight * 1.01,
                    "{borg} stops rising at once: {speed} then {}",
                    state.vertical_speed
                );
                speed = state.vertical_speed;
                highest = highest.max(state.position.y);
            }
            assert!(
                highest - ground > least,
                "{borg} only rises by {}",
                highest - ground
            );
        }
    }
}

#[test]
fn a_two_armed_machine_shoots_with_one_arm_after_the_other_press() {
    for library in libraries() {
        for borg in TWO_ARMED {
            let mut duel = duel(library, borg);
            let before = duel.state(duel.fighter).ammunition["shot"].count;
            let mut roles = BTreeSet::new();
            for tick in 0..LONG_TICKS {
                duel.run(1, |_| command(Press::Shot, tick));
                roles.insert(duel.state(duel.fighter).body.role.to_string());
            }
            let left = duel.state(duel.fighter).ammunition["shot"].count;
            assert!(roles.contains("shot"), "{borg}: {roles:?}");
            assert_eq!(before - left, 1, "{borg}");
        }
    }
}
