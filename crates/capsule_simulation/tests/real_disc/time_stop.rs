//! A unit that stops the time of all the others.

use capsule_content::definition::borg::BorgDefinition;
use capsule_content::library::ContentLibrary;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitSound;
use glam::Vec2;

use crate::duel::Duel;
use crate::shooting::{Shot, shooter_of};
use crate::support::{Spawner, WALK_TILT, battle, libraries, libraries_with, spawn};

const NINJA: &str = "pl0000";
/// A soldier, whose jets are heard as long as they burn.
const SOLDIER: &str = "pl0615";
const STOP_TICKS: u32 = 60;
const LONGEST_WAIT: u32 = 30;
/// Ticks in which the attack that stops the time does so.
const LONGEST_AIM: u32 = 180;

/// Makes the attacks of a borg stop the time.
fn stop_time(borg: &mut BorgDefinition) {
    for plan in borg.plans.values_mut() {
        if let Some(stage) = plan.stages.first_mut() {
            stage.start.stops_time = Some(STOP_TICKS);
        }
    }
}

/// The borgs of the disc, with a ninja whose attacks stop the time.
fn stopping(mut library: ContentLibrary) -> ContentLibrary {
    let ninja = NINJA.parse().expect("a valid name");
    stop_time(library.borgs.get_mut(&ninja).expect("the ninja"));
    library
}

/// The fighter attacks at once while the other one walks.
fn run(duel: &mut Duel, attacks: bool) {
    let fighter = duel.fighter;
    let command = |unit| UnitCommand {
        attack: unit == fighter && attacks,
        stick: if unit == fighter {
            Vec2::ZERO
        } else {
            Vec2::X * WALK_TILT
        },
        ..UnitCommand::default()
    };
    duel.battle.advance(command).expect("no script fails");
}

/// Holds the special button for some ticks, then tells whether the time stops once it is up.
fn stops_after(duel: &mut Duel, ticks: u32) -> bool {
    duel.run(ticks, |_| UnitCommand {
        special: true,
        ..UnitCommand::default()
    });
    (0..LONGEST_AIM).any(|_| {
        duel.run(1, |_| UnitCommand::default());
        duel.battle.time_is_stopped()
    })
}

#[test]
fn a_borg_that_has_stopped_the_time_gathers_nothing_until_it_goes_on() {
    const SAMURAI: &str = "pl0707";
    const MARGIN: u32 = 40;
    for library in libraries() {
        let samurai = SAMURAI.parse().expect("a valid name");
        let charge = library.borgs[&samurai].weapons["special"].charge;
        let charge = charge.expect("a strong attack") as u32;
        let mut duel = Duel::new(library, &samurai, 1500.0);
        assert!(stops_after(&mut duel, charge + MARGIN));
        let mut stopped = 0;
        while duel.battle.time_is_stopped() {
            duel.run(1, |_| UnitCommand {
                special: true,
                ..UnitCommand::default()
            });
            stopped += 1;
        }
        assert!(stopped > MARGIN, "{stopped}");
        assert!(duel.effects.contains("time_stop_flash"), "{:?}", duel.effects);
        assert!(!stops_after(&mut duel, charge + MARGIN - stopped));
        assert!(stops_after(&mut duel, charge + MARGIN));
    }
}

#[test]
fn a_unit_that_stops_the_time_moves_alone_for_a_while() {
    for library in libraries_with("none").into_iter().map(stopping) {
        let ninja = NINJA.parse().expect("a valid name");
        let mut duel = Duel::new(&library, &ninja, 200.0);
        let stops = (0..LONGEST_WAIT).any(|tick| {
            run(&mut duel, tick == 0);
            duel.battle.time_is_stopped()
        });
        assert!(stops, "{:?}", duel.state(duel.fighter).body.action);
        let place = duel.state(duel.victim).position;
        let ticks = duel.state(duel.fighter).body.ticks;
        run(&mut duel, false);
        assert!(duel.state(duel.fighter).body.ticks > ticks);
        let mut stopped = 2;
        while duel.battle.time_is_stopped() && stopped <= STOP_TICKS {
            assert_eq!(duel.state(duel.victim).position, place);
            run(&mut duel, false);
            stopped += 1;
        }
        assert_eq!(stopped, STOP_TICKS);
        for _ in 0..LONGEST_WAIT {
            run(&mut duel, false);
        }
        assert!(duel.state(duel.victim).position.distance(place) > 1.0);
    }
}

#[test]
fn a_rope_lets_go_of_the_unit_that_has_stopped_the_time() {
    const DISTANCE: f32 = 900.0;
    const PRESS_PERIOD: u32 = 5;
    /// Ticks in which the rope reaches the unit, and in which this one can attack again.
    const LONGEST_FLIGHT: u32 = 120;
    /// Ticks a rope would hold for longer than.
    const FEW_TICKS: u32 = 2;
    for library in libraries() {
        let ninja = NINJA.parse().expect("a valid name");
        let mut stopper = library.borgs[&ninja].clone();
        stop_time(&mut stopper);
        let ground = battle(library);
        let mut spawner = Spawner::new(library);
        let shooter = spawner.spawn_borg(&ground, &ninja, shooter_of(library, Shot("pl0201", "special")));
        let stopper = spawner.spawn_borg(&ground, &ninja, stopper);
        let mut duel = Duel::against(ground, shooter, stopper, DISTANCE);
        let (fighter, victim) = (duel.fighter, duel.victim);
        let is_held = |duel: &Duel| {
            let mut things = duel.battle.projectiles().iter();
            things.any(|thing| thing.held_unit() == Some(victim))
        };
        let press = |duel: &mut Duel, unit, tick| {
            let command = |other| UnitCommand {
                attack: other == unit && tick % PRESS_PERIOD == 0,
                ..UnitCommand::default()
            };
            duel.battle.advance(command).expect("no script fails");
        };
        let is_caught = (0..LONGEST_FLIGHT).any(|tick| {
            press(&mut duel, fighter, tick.min(1));
            is_held(&duel)
        });
        assert!(is_caught);
        let stops = (0..LONGEST_FLIGHT).any(|tick| {
            press(&mut duel, victim, tick);
            duel.battle.time_is_stopped()
        });
        assert!(stops && is_held(&duel), "{stops}");
        while duel.battle.time_is_stopped() {
            assert!(is_held(&duel));
            press(&mut duel, victim, 1);
        }
        for _ in 0..FEW_TICKS {
            press(&mut duel, victim, 1);
        }
        assert!(!is_held(&duel));
    }
}

#[test]
fn what_a_unit_out_of_time_holds_is_heard_again_when_it_moves() {
    for library in libraries_with("none").into_iter().map(stopping) {
        let mut battle = battle(&library);
        let mut placed = |borg: &str| spawn(&library, &mut battle, &borg.parse().expect("a valid name"));
        let (ninja, soldier) = (placed(NINJA), placed(SOLDIER));
        let mut duel = Duel::against(battle, ninja, soldier, 1500.0);
        let (fighter, victim) = (duel.fighter, duel.victim);
        let jets = UnitSound::Held("jets".into());
        let mut held = Vec::new();
        for tick in 0..LONGEST_WAIT + STOP_TICKS {
            let command = |unit| UnitCommand {
                attack: unit == fighter && tick == LONGEST_WAIT / 2,
                jump: unit == victim,
                ..UnitCommand::default()
            };
            duel.battle.advance(command).expect("no script fails");
            let mut sounds = duel.battle.sounds().iter();
            let is_held = sounds.any(|heard| heard.unit == Some(victim) && heard.sound == jets);
            held.push((duel.battle.time_is_stopped(), is_held));
        }
        let first = held.iter().position(|(is_stopped, _)| *is_stopped);
        let first = first.expect("the time stops");
        let last = held.iter().rposition(|(is_stopped, _)| *is_stopped);
        let last = last.expect("the time stops");
        assert!(held[first - 1].1 && held[last + 1].1, "{held:?}");
        assert!(
            held[first + 1..last].iter().all(|(_, is_held)| !is_held),
            "{held:?}"
        );
    }
}
