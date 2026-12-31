//! What leaves the borgs besides their usual shots: the waves of their blades, their wires and the weapons they throw.

use std::collections::BTreeSet;

use capsule_content::library::ContentLibrary;
use capsule_simulation::input::UnitCommand;

use crate::duel::{Duel, attack_every};
use crate::support::libraries;

/// Distance at which a borg strikes instead of shooting.
const STRIKING_DISTANCE: f32 = 200.0;
const SHOOTING_DISTANCE: f32 = 800.0;
const FIGHT_TICKS: u32 = 300;
/// Tips of what spins, which each leave a trail.
const TIPS: usize = 4;
/// Ticks between two presses of a button.
const PRESS_PERIOD: u32 = 10;

fn duel(library: &ContentLibrary, borg: &str, distance: f32) -> Duel {
    Duel::new(library, &borg.parse().expect("a valid name"), distance)
}

/// Runs a duel and gives the names of what its fighter has thrown.
fn thrown(duel: &mut Duel, command: impl Fn(u32) -> UnitCommand) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for tick in 0..FIGHT_TICKS {
        duel.run(1, |_| command(tick));
        let fighter = duel.fighter;
        let shots = duel.battle.projectiles().iter();
        names.extend(
            shots
                .filter(|shot| shot.owner == fighter)
                .map(|shot| shot.name.to_string()),
        );
    }
    names
}

fn special_every(ticks: u32) -> impl Fn(u32) -> UnitCommand {
    move |tick| UnitCommand {
        special: tick % ticks == 0,
        ..UnitCommand::default()
    }
}

#[test]
fn blades_throw_their_waves() {
    for library in libraries() {
        for borg in ["pl0000", "pl0002", "pl0200", "pl0204", "pl0205", "pl0800"] {
            let mut duel = duel(library, borg, STRIKING_DISTANCE);
            let names = thrown(&mut duel, attack_every(PRESS_PERIOD));
            assert!(
                names.iter().any(|name| name.starts_with("slash")),
                "{borg}: {names:?}"
            );
        }
    }
}

#[test]
fn a_wave_goes_on_after_it_has_struck() {
    for library in libraries() {
        let mut duel = duel(library, "pl0800", STRIKING_DISTANCE);
        let mut lasted = 0;
        for tick in 0..PRESS_PERIOD * 3 {
            duel.run(1, |_| attack_every(FIGHT_TICKS)(tick));
            let is_struck = duel.battle.hits().iter().any(|hit| hit.is_shot);
            let is_there = duel
                .battle
                .projectiles()
                .iter()
                .any(|shot| shot.name.starts_with("slash"));
            assert!(is_there || !is_struck, "the wave is gone at once");
            lasted += u32::from(is_there);
        }
        assert!(lasted > 1, "{lasted}");
    }
}

#[test]
fn a_thrown_weapon_strikes_and_leaves_its_hand_until_it_comes_back() {
    for library in libraries() {
        let mut duel = duel(library, "pl0202", SHOOTING_DISTANCE);
        let health = duel.state(duel.victim).health;
        let names = thrown(&mut duel, special_every(FIGHT_TICKS));
        assert!(names.contains("special"), "{names:?}");
        assert!(duel.state(duel.victim).health < health);
    }
}

#[test]
fn a_wire_leaves_whatever_the_unit_does() {
    for library in libraries() {
        let mut duel = duel(library, "pl0103", SHOOTING_DISTANCE);
        let command = |tick| UnitCommand {
            attack: true,
            ..special_every(PRESS_PERIOD)(tick)
        };
        let names = thrown(&mut duel, command);
        assert!(names.contains("wire"), "{names:?}");
    }
}

#[test]
fn the_tips_of_what_a_unit_spins_leave_trails() {
    for library in libraries() {
        for (borg, part) in [("pl0001", "shuriken"), ("pl0007", "disc")] {
            let mut duel = duel(library, borg, SHOOTING_DISTANCE);
            let mut most = 0;
            for tick in 0..FIGHT_TICKS {
                duel.run(1, |_| special_every(FIGHT_TICKS)(tick));
                let unit = duel.battle.unit(duel.fighter).expect("the fighter");
                let trails = unit.trails(1.0);
                let tied =
                    trails.filter(|(trail, places)| trail.part.as_deref() == Some(part) && places.len() > 1);
                most = most.max(tied.count());
            }
            assert!(most >= TIPS, "{borg}: {most}");
        }
    }
}
