//! Every attack of every borg, from each thing it can be doing.

use std::collections::{BTreeMap, BTreeSet};

use capsule_content::definition::borg::BorgDefinition;
use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_simulation::input::UnitCommand;
use glam::Vec2;
use rayon::prelude::*;

use crate::duel::Duel;
use crate::support::{Spawner, WALK_TILT, libraries, tried_borgs};

/// Longest time a borg takes to do what comes before its attack.
const APPROACH_TICKS: u32 = 200;
/// Longest time an attack takes.
const ATTACK_TICKS: u32 = 600;
/// Time the button of the attack is pressed again and again.
const PRESSED_TICKS: u32 = 64;
const PRESS_PERIOD: u32 = 8;
/// When the button is pressed once more, for the attacks that go on until then.
const LAST_PRESS_TICK: u32 = 400;
/// Time that is enough for a weapon to start to gather, and for the attack of the first press to end.
const CHARGE_MARGIN_TICKS: u32 = 100;
/// Distance of the target of a charged attack, too far for what the button does while it is still held.
const CHARGED_DISTANCE: f32 = 1500.0;
/// Attacks that a borg alone never starts, since it is only carried once two borgs have become one.
const CARRIED_ATTACKS: [&str; 1] = ["carried_attack"];
/// Beginnings of the names of the roles that attack.
const ATTACK_ROLES: [&str; 4] = ["near", "shot", "special", "lunge"];
/// Borgs that hold a pose without end when they shoot while they rush: they fly on until something cuts it short.
const HELD_RUSH_SHOTS: [&str; 8] = [
    "pl0b00", "pl0b01", "pl0b02", "pl0b03", "pl0b04", "pl0b05", "pl0b06", "pl0b07",
];
/// Distances of the target: within reach of a strike, and out of it.
const DISTANCES: [f32; 2] = [200.0, 1500.0];
/// Borgs too wide for the reach of a strike.
///
/// Two of them this near push each other until one is over the other, where none of their guns can turn to its target.
const FORTRESSES: [&str; 2] = ["pl0e00", "pl0e05"];

/// What the borg does before it attacks.
struct Approach {
    stance: &'static str,
    command: fn(u32) -> UnitCommand,
}

const APPROACHES: [Approach; 7] = [
    Approach {
        stance: "standing",
        command: |_| UnitCommand::default(),
    },
    Approach {
        stance: "running",
        command: |_| UnitCommand {
            stick: Vec2::X * WALK_TILT,
            ..UnitCommand::default()
        },
    },
    Approach {
        stance: "stepping",
        command: |tick| sideways(tick % 6 < 3),
    },
    Approach {
        stance: "airborne",
        command: |_| UnitCommand {
            jump: true,
            ..UnitCommand::default()
        },
    },
    Approach {
        stance: "boosting",
        command: |tick| UnitCommand {
            jump: tick % 16 < 12,
            ..sideways(tick > 12)
        },
    },
    // The borgs with wings only rush with the special button.
    // A flight on jets falls rather than rushes in the tick where the jump button is let go.
    Approach {
        stance: "boosting",
        command: |tick| UnitCommand {
            jump: tick <= 24,
            special: tick == 24,
            ..UnitCommand::default()
        },
    },
    Approach {
        stance: "landing",
        command: |tick| UnitCommand {
            jump: tick == 0,
            ..UnitCommand::default()
        },
    },
];

fn sideways(moves: bool) -> UnitCommand {
    UnitCommand {
        stick: if moves { Vec2::X } else { Vec2::ZERO },
        ..UnitCommand::default()
    }
}

/// Presses a button besides what a command does.
type Press = fn(UnitCommand) -> UnitCommand;

/// What an attack did.
#[derive(Debug, Default)]
pub struct Outcome {
    /// Sequences it played, by role.
    pub roles: BTreeMap<String, Vec<String>>,
    actions: BTreeSet<String>,
    damage: f32,
    pub is_over: bool,
}

fn is_attack(role: &str) -> bool {
    ATTACK_ROLES.iter().any(|attack| role.starts_with(attack))
}

/// Actions some borgs attack with.
pub fn attack_actions<'a>(borgs: impl IntoIterator<Item = &'a BorgDefinition>) -> BTreeSet<&'a str> {
    let roles = borgs.into_iter().flat_map(|borg| &borg.actions);
    roles
        .filter(|(role, _)| is_attack(role))
        .map(|(_, action)| action.as_str())
        .collect()
}

/// The distances of the target a borg attacks from.
fn distances(borg: &DefinitionId) -> &'static [f32] {
    let nearest = usize::from(FORTRESSES.contains(&borg.as_str()));
    &DISTANCES[nearest..]
}

/// Brings the borg to a stance, attacks and waits for the end, or gives nothing when it never takes the stance.
fn attack(
    spawner: &mut Spawner,
    borg: &DefinitionId,
    approach: &Approach,
    distance: f32,
    press: Press,
) -> Option<Outcome> {
    let mut duel = Duel::with(spawner, borg, distance);
    let is_ready = (0..APPROACH_TICKS).any(|tick| {
        duel.run(1, |_| (approach.command)(tick));
        duel.state(duel.fighter).body.stance == approach.stance
    });
    is_ready.then(|| {
        let is_pressed = |tick| tick < PRESSED_TICKS && tick % PRESS_PERIOD == 0 || tick == LAST_PRESS_TICK;
        watch(&mut duel, |tick| {
            let command = UnitCommand::default();
            if is_pressed(tick) { press(command) } else { command }
        })
    })
}

/// Follows the attacks of the fighter until the last one is over.
fn watch(duel: &mut Duel, command: impl Fn(u32) -> UnitCommand) -> Outcome {
    let health = duel.state(duel.victim).health;
    let mut outcome = Outcome::default();
    for tick in 0..ATTACK_TICKS {
        duel.run(1, |_| command(tick));
        let state = duel.state(duel.fighter);
        let mut attacks = false;
        for layer in std::iter::once(&state.body).chain(&state.upper) {
            if is_attack(&layer.role) {
                attacks = true;
                outcome.actions.insert(layer.action.to_string());
                let sequences = outcome.roles.entry(layer.role.to_string()).or_default();
                let name = layer.sequence.name.as_deref().unwrap_or_default().to_owned();
                if sequences.last() != Some(&name) {
                    sequences.push(name);
                }
            }
        }
        if !attacks && tick >= PRESSED_TICKS {
            outcome.is_over = true;
            break;
        }
    }
    outcome.damage = health - duel.state(duel.victim).health;
    outcome
}

/// Charges an attack, brings the borg to a stance and lets the button go, or gives nothing when it never takes the stance.
fn charged_attack(
    spawner: &mut Spawner,
    borg: &DefinitionId,
    approach: &Approach,
    charge: f32,
    press: Press,
) -> Option<Outcome> {
    let mut duel = Duel::with(spawner, borg, CHARGED_DISTANCE);
    duel.run(charge as u32 + CHARGE_MARGIN_TICKS, |_| {
        press(UnitCommand::default())
    });
    let is_ready = (0..APPROACH_TICKS).any(|tick| {
        duel.run(1, |_| press((approach.command)(tick)));
        duel.state(duel.fighter).body.stance == approach.stance
    });
    is_ready.then(|| watch(&mut duel, |_| UnitCommand::default()))
}

/// Presses the attack button or the special one.
const BUTTONS: [(&str, Press); 2] = [
    ("shot", |command| UnitCommand {
        attack: true,
        ..command
    }),
    ("special", |command| UnitCommand {
        special: true,
        ..command
    }),
];

/// Every attack of a borg, with how it is made.
pub fn attacks_of(library: &ContentLibrary, borg: &DefinitionId) -> Vec<(String, Outcome)> {
    let mut spawner = Spawner::new(library);
    let mut outcomes = Vec::new();
    for approach in &APPROACHES {
        for &distance in distances(borg) {
            for (button, press) in BUTTONS {
                let Some(outcome) = attack(&mut spawner, borg, approach, distance, press) else {
                    continue;
                };
                let summary = format!("{borg} {button} {} {distance}", approach.stance);
                outcomes.push((summary, outcome));
            }
        }
    }
    outcomes
}

/// The attacks of a borg that it must charge, and that do not start or do not end.
pub fn failed_charges(
    library: &ContentLibrary,
    borg: &DefinitionId,
    definition: &BorgDefinition,
) -> Vec<(String, Outcome)> {
    let mut spawner = Spawner::new(library);
    let mut failures = Vec::new();
    for (weapon, press) in BUTTONS {
        let role = format!("{weapon}_charged");
        let Some(charge) = definition.weapons.get(weapon).and_then(|weapon| weapon.charge) else {
            continue;
        };
        if !definition.actions.contains_key(role.as_str()) {
            continue;
        }
        for approach in &APPROACHES {
            let Some(outcome) = charged_attack(&mut spawner, borg, approach, charge, press) else {
                continue;
            };
            let is_played = outcome.roles.keys().any(|played| played.starts_with(&role));
            if !is_played || !outcome.is_over {
                failures.push((format!("{borg} {role} {}", approach.stance), outcome));
            }
        }
    }
    failures
}

#[test]
fn every_attack_of_every_borg_starts_and_ends() {
    for library in libraries() {
        let borgs = tried_borgs(library);
        let attacks: Vec<_> = borgs
            .par_iter()
            .flat_map_iter(|(borg, _)| attacks_of(library, borg))
            .collect();
        for attack in &attacks {
            println!("{attack:?}");
        }
        let is_held = |summary: &str, attack: &Outcome| {
            attack.roles.contains_key("shot_in_boost")
                && HELD_RUSH_SHOTS.iter().any(|borg| summary.starts_with(borg))
        };
        let endless: Vec<_> = attacks
            .iter()
            .filter(|(summary, attack)| !attack.is_over && !is_held(summary, attack))
            .collect();
        assert!(endless.is_empty(), "{endless:#?}");
        let played = attacks.iter().flat_map(|(_, attack)| &attack.actions);
        let played: BTreeSet<_> = played.map(String::as_str).collect();
        let unused: Vec<_> = attack_actions(borgs.iter().map(|(_, borg)| *borg))
            .into_iter()
            .filter(|action| !played.contains(*action))
            .filter(|action| !CARRIED_ATTACKS.contains(action))
            .collect();
        assert!(unused.is_empty(), "attacks never used: {unused:?}");
    }
}

#[test]
fn every_charged_attack_starts_and_ends() {
    for library in libraries() {
        let borgs = tried_borgs(library);
        let failures: Vec<_> = borgs
            .par_iter()
            .flat_map_iter(|(borg, definition)| failed_charges(library, borg, definition))
            .collect();
        assert!(failures.is_empty(), "{failures:#?}");
    }
}
