//! What leaves the units that are defeated for the borgs that gather it.

use capsule_simulation::input::UnitCommand;
use glam::Vec3;

use crate::duel::{Duel, attack_every};
use crate::support::{libraries_with, with_frail};

/// A borg that gathers souls, and one of the same family that does not.
const GATHERER: &str = "pl0701";
const OTHER: &str = "pl0700";
const NAME: &str = "soul";
const DISTANCE: f32 = 250.0;
const FIGHT_TICKS: u32 = 900;
/// Longest time a soul lasts.
const SOUL_TICKS: u32 = 1000;
/// Farthest a soul can be from the middle of a unit as it leaves it or reaches it, its last way included.
const NEAR: f32 = 250.0;

/// Where a soul is in each tick there is one, once a unit has defeated another one of its kind, and where that one fell.
fn souls(borg: &str) -> Vec<(Vec<Vec3>, Vec3, Duel)> {
    let libraries = libraries_with("none").into_iter();
    libraries
        .map(|library| {
            let library = with_frail(library, borg);
            let mut duel = Duel::new(&library, &borg.parse().expect("a valid name"), DISTANCE);
            let mut places = Vec::new();
            let mut fallen = None;
            for tick in 0..FIGHT_TICKS + SOUL_TICKS {
                let command = attack_every(30)(tick);
                let victim = duel.state(duel.victim);
                if victim.is_defeated && fallen.is_none() {
                    fallen = Some(victim.position);
                }
                let is_over = fallen.is_some();
                duel.run(1, |_| if is_over { UnitCommand::default() } else { command });
                let flying = duel.battle.projectiles().iter();
                places.extend(
                    flying
                        .filter(|thing| thing.name == NAME)
                        .map(|thing| thing.position),
                );
            }
            (places, fallen.expect("a unit that is defeated"), duel)
        })
        .collect()
}

#[test]
fn a_soul_goes_from_a_defeated_unit_to_the_one_that_gathers_it() {
    for (places, fallen, duel) in souls(GATHERER) {
        let first = places.first().expect("a soul");
        let last = places.last().expect("a soul");
        assert!(places.len() < SOUL_TICKS as usize, "{}", places.len());
        assert!(first.distance(fallen) < NEAR, "{first} {fallen}");
        assert!(last.distance(duel.state(duel.fighter).position) < NEAR, "{last}");
    }
}

#[test]
fn nothing_leaves_a_unit_for_the_others() {
    for (places, _, _) in souls(OTHER) {
        assert!(places.is_empty());
    }
}
