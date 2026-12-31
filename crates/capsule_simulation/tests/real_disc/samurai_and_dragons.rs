//! The attacks of the borgs with swords and of the dragons hurt their target from everything they can do before, but for
//! those that miss it in the original.

use capsule_content::library::ContentLibrary;
use capsule_simulation::input::UnitCommand;
use rayon::prelude::*;

use crate::attack_start::AttackStart;
use crate::attack_trial::AttackTrial;
use crate::support::libraries;

use AttackStart::{Airborne, Boosting, Landing, Running, Standing, Stepping};

const STARTS: [AttackStart; 5] = [Standing, Running, Stepping, Landing, Airborne];
/// Borgs with a near attack in every stance, and the distance they strike from.
const NEAR_ATTACKS: [(&str, f32); 26] = [
    ("pl0700", 450.0),
    ("pl0701", 450.0),
    ("pl0702", 450.0),
    ("pl0703", 450.0),
    ("pl0704", 450.0),
    ("pl0705", 450.0),
    ("pl0706", 450.0),
    ("pl0707", 450.0),
    ("pl0708", 450.0),
    ("pl0709", 450.0),
    ("pl070a", 450.0),
    ("pl070b", 450.0),
    ("pl070c", 450.0),
    ("pl070d", 450.0),
    ("pl0800", 450.0),
    ("pl0801", 450.0),
    ("pl0802", 450.0),
    ("pl0804", 450.0),
    ("pl0805", 450.0),
    ("pl0807", 450.0),
    ("pl0808", 450.0),
    ("pl080a", 450.0),
    ("pl080a_as_pl080b", 250.0),
    ("pl080c", 450.0),
    ("pl080d", 450.0),
    ("pl080e", 450.0),
];
/// Borgs whose special attack strikes in every stance, and the distance they strike from.
const SPECIAL_ATTACKS: [(&str, f32); 13] = [
    ("pl0700", 450.0),
    ("pl0701", 450.0),
    ("pl0702", 450.0),
    ("pl0703", 450.0),
    ("pl0705", 450.0),
    ("pl0708", 450.0),
    ("pl0709", 450.0),
    ("pl070a", 450.0),
    ("pl070b", 450.0),
    ("pl070c", 450.0),
    ("pl070d", 450.0),
    ("pl0800", 450.0),
    ("pl0808", 450.0),
];
/// Borgs that boost too far above their target to strike it.
const HIGH_BOOSTS: [&str; 4] = ["pl0800", "pl0801", "pl0802", "pl080a_as_pl080b"];
/// Borgs whose special attack goes over the target when they boost.
const HIGH_SPECIALS: [&str; 4] = ["pl0703", "pl070c", "pl070d", "pl0800"];
/// Near attacks that pass beside the target in the original too.
const MISSED_STRIKES: [&str; 1] = ["pl0802 while Airborne"];
/// Special attacks that pass beside the target in the original too.
const MISSED_SPECIALS: [&str; 3] = [
    "pl0703 while Airborne",
    "pl0705 while Airborne",
    "pl070b while Airborne",
];

/// The attacks that miss, some borgs being too high when they boost.
fn misses(
    library: &ContentLibrary,
    attacks: &[(&'static str, f32)],
    high: &[&str],
    button: UnitCommand,
) -> Vec<String> {
    let trials = |&(borg, distance): &(&'static str, f32)| {
        let boost = (!high.contains(&borg)).then_some(Boosting);
        let starts = STARTS.into_iter().chain(boost);
        starts.map(move |start| AttackTrial {
            borg,
            victim: borg,
            distance,
            start,
            button,
        })
    };
    let trials: Vec<_> = attacks.iter().flat_map(trials).collect();
    let misses = trials.par_iter().filter(|trial| trial.run(library).damage <= 0.0);
    let misses = misses.map(|trial| format!("{} while {:?}", trial.borg, trial.start));
    misses.collect()
}

#[test]
fn swords_and_claws_reach_a_target_from_every_stance() {
    let attack = UnitCommand {
        attack: true,
        ..UnitCommand::default()
    };
    for library in libraries() {
        assert_eq!(
            misses(library, &NEAR_ATTACKS, &HIGH_BOOSTS, attack),
            MISSED_STRIKES
        );
    }
}

#[test]
fn the_special_strikes_reach_a_target_from_every_stance() {
    let special = UnitCommand {
        special: true,
        ..UnitCommand::default()
    };
    for library in libraries() {
        let misses = misses(library, &SPECIAL_ATTACKS, &HIGH_SPECIALS, special);
        assert_eq!(misses, MISSED_SPECIALS);
    }
}
