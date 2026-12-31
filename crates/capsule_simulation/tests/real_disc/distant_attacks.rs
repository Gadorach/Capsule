//! The shots and the special attacks of the borgs reach a small target from everything they can do before.

use capsule_content::library::ContentLibrary;
use capsule_simulation::input::UnitCommand;
use rayon::prelude::*;

use crate::attack_start::AttackStart;
use crate::attack_trial::{AttackResult, AttackTrial};
use crate::support::libraries;

use AttackStart::{Airborne, Boosting, Landing, Running, Standing, Stepping};

/// A borg small enough for the attacks that go along the ground.
const VICTIM: &str = "pl0615";
const EVERY_START: &[AttackStart] = &[Standing, Running, Stepping, Landing, Airborne, Boosting];
/// What the machines that never step do before they shoot from the ground.
const HEAVY_STARTS: &[AttackStart] = &[Standing, Running, Landing];

/// Borgs that do the same thing.
struct AttackKind {
    borgs: &'static [&'static str],
    distance: f32,
    starts: &'static [AttackStart],
}

/// Attacks of the shot button.
const SHOTS: [AttackKind; 5] = [
    AttackKind {
        borgs: &[
            "pl0500", "pl0503", "pl0509", "pl050a", "pl050c", "pl050f", "pl0515", "pl0516",
        ],
        distance: 900.0,
        starts: HEAVY_STARTS,
    },
    AttackKind {
        borgs: &["pl0502", "pl050e"],
        distance: 900.0,
        starts: &[Standing, Running, Landing, Airborne],
    },
    AttackKind {
        borgs: &["pl0501", "pl050b", "pl050d", "pl0517"],
        distance: 900.0,
        starts: EVERY_START,
    },
    AttackKind {
        borgs: &[
            "pl0900", "pl0901", "pl0902", "pl0903", "pl0904", "pl0906", "pl0907", "pl0908", "pl0909",
            "pl090a", "pl090c", "pl090d",
        ],
        distance: 700.0,
        starts: EVERY_START,
    },
    AttackKind {
        borgs: &["pl090b"],
        distance: 700.0,
        starts: &[Standing, Running, Stepping, Landing],
    },
];
/// Special attacks that hurt: kicks, breaths, and guns that leave the body.
const SPECIALS: [AttackKind; 4] = [
    AttackKind {
        borgs: &["pl0400", "pl0406", "pl040a"],
        distance: 900.0,
        starts: EVERY_START,
    },
    AttackKind {
        borgs: &["pl0500", "pl0509", "pl050a"],
        distance: 1800.0,
        starts: HEAVY_STARTS,
    },
    AttackKind {
        borgs: &["pl050c", "pl0515", "pl0516"],
        distance: 900.0,
        starts: HEAVY_STARTS,
    },
    AttackKind {
        borgs: &["pl0503", "pl0506", "pl050f", "pl0512"],
        distance: 900.0,
        starts: HEAVY_STARTS,
    },
];
/// Special attacks that only touch: the spells, and what gives health.
const SPELLS: [AttackKind; 2] = [
    AttackKind {
        borgs: &["pl0902", "pl0907", "pl0909", "pl090c"],
        distance: 700.0,
        starts: EVERY_START,
    },
    // What they ride flies level: from the air, it goes over the target.
    AttackKind {
        borgs: &["pl0900", "pl0906", "pl0908", "pl090d"],
        distance: 700.0,
        starts: &[Standing, Running, Stepping, Landing],
    },
];

/// Presses the button of some attacks, and gives those that do not go as they should.
fn failures(
    library: &ContentLibrary,
    kinds: &[AttackKind],
    button: UnitCommand,
    is_right: fn(&AttackResult) -> bool,
) -> Vec<String> {
    let trials: Vec<_> = trials(kinds, button).collect();
    let results = trials.par_iter().map(|trial| (trial, trial.run(library)));
    let failures = results.filter(|(_, result)| !is_right(result));
    failures
        .map(|(trial, result)| format!("{trial:?} gives {result:?}"))
        .collect()
}

fn trials(kinds: &[AttackKind], button: UnitCommand) -> impl Iterator<Item = AttackTrial<'static>> {
    kinds.iter().flat_map(move |kind| {
        kind.borgs.iter().flat_map(move |borg| {
            kind.starts.iter().map(move |&start| AttackTrial {
                borg,
                victim: VICTIM,
                distance: kind.distance,
                start,
                button,
            })
        })
    })
}

#[test]
fn the_shots_reach_a_distant_target_from_every_stance() {
    let attack = UnitCommand {
        attack: true,
        ..UnitCommand::default()
    };
    for library in libraries() {
        let failures = failures(library, &SHOTS, attack, |result| result.damage > 0.0);
        assert!(failures.is_empty(), "{failures:#?}");
    }
}

#[test]
fn the_special_attacks_reach_a_distant_target_from_every_stance() {
    let special = UnitCommand {
        special: true,
        ..UnitCommand::default()
    };
    for library in libraries() {
        let mut failed = failures(library, &SPECIALS, special, |result| result.damage > 0.0);
        failed.extend(failures(library, &SPELLS, special, |result| {
            result.hits > 0 && result.damage <= 0.0
        }));
        assert!(failed.is_empty(), "{failed:#?}");
    }
}
