//! What the flying machines lift, catch and go off on.

use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::{Battle, BattleRules, UnitSpawn};
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitId;
use glam::{Vec2, Vec3};

use crate::duel::Duel;
use crate::support::{Spawner, battle, libraries};

/// What stands on the ground and does nothing.
const TARGET: &str = "pl0600";
/// Time that is enough to charge any attack.
const CHARGE_TICKS: u32 = 400;
/// Longer than a hull stays out, and than anything flies to its target here.
const LONGEST_TICKS: u32 = 700;
/// Time a great blast lasts.
const BLAST_TICKS: u32 = 120;
/// The bombs that fly by themselves, how high they start and how far from their target.
const BOMBS: [(&str, f32, f32); 2] = [("pl0d06", 300.0, 1500.0), ("pl0d07", 600.0, 1450.0)];
/// Longer than what lifts a unit onto another one takes.
const LIFT_TICKS: u32 = 400;

fn id(name: &str) -> DefinitionId {
    name.parse().expect("a valid name")
}

/// Two borgs at some distance.
fn duel(library: &ContentLibrary, names: [&str; 2], distance: f32) -> Duel {
    let mut battle = battle(library);
    let mut spawner = Spawner::new(library);
    let fighter = spawner.spawn(&mut battle, &id(names[0]));
    let victim = spawner.spawn(&mut battle, &id(names[1]));
    Duel::against(battle, fighter, victim, distance)
}

/// The two units of a duel, `distance` being the one between them on the ground.
fn gap(duel: &Duel) -> f32 {
    let [first, second] = [duel.fighter, duel.victim].map(|unit| duel.state(unit).position);
    (second - first).with_y(0.0).length()
}

/// How many of the things it has sent under a name are there.
fn count(duel: &Duel, name: &str) -> usize {
    let things = duel.battle.projectiles().iter();
    things.filter(|thing| thing.name.starts_with(name)).count()
}

#[test]
fn a_helicopter_pulls_what_its_hull_catches() {
    for library in libraries() {
        let mut duel = duel(library, ["pl0d02", TARGET], 1500.0);
        let start = gap(&duel);
        duel.run(CHARGE_TICKS, |tick| UnitCommand {
            special: tick + 1 < CHARGE_TICKS,
            ..UnitCommand::default()
        });
        let mut nearest = start;
        let mut most = 0;
        for _ in 0..LONGEST_TICKS {
            duel.run(1, |_| UnitCommand::default());
            nearest = nearest.min(gap(&duel));
            most = most.max(count(&duel, "special_charged"));
        }
        assert_eq!(most, 1);
        assert!(nearest < start / 2.0, "{nearest} {start}");
        duel.run(LONGEST_TICKS, |_| UnitCommand::default());
        assert_eq!(count(&duel, "special_charged"), 0);
    }
}

#[test]
fn a_flying_bomb_is_lost_with_what_it_touches() {
    for library in libraries() {
        for (bomb, height, distance) in BOMBS {
            let mut battle = battle(library);
            let mut spawner = Spawner::new(library);
            let bomb_unit = spawner.spawn(&mut battle, &id(bomb));
            let target = spawner.spawn(&mut battle, &id(TARGET));
            let above = UnitSpawn {
                position: bomb_unit.position + Vec3::Y * height,
                ..bomb_unit
            };
            let mut duel = Duel::against(battle, above, target, distance);
            let health = duel.state(duel.victim).health;
            let falls = UnitCommand {
                stick: Vec2::Y,
                special: true,
                ..UnitCommand::default()
            };
            assert!(duel.state(duel.fighter).position.y > 0.0, "{bomb}");
            let ticks = (0..LONGEST_TICKS).take_while(|_| {
                duel.run(1, |_| falls);
                !duel.state(duel.fighter).is_defeated
            });
            assert!(ticks.count() < LONGEST_TICKS as usize, "{bomb}");
            duel.run(BLAST_TICKS, |_| UnitCommand::default());
            assert!(duel.state(duel.victim).health < health, "{bomb}");
        }
    }
}

#[test]
fn falling_bombs_keep_their_flight_and_impact_ticks() {
    for library in libraries() {
        for (fighter, special) in [("pl0d01", false), ("pl0d04", true), ("pl0620", true)] {
            let [mut reference, mut native] = Duel::scripted_and_native(library, &id(fighter), 1200.);
            let mut flight = 0;
            let mut blast = false;
            for tick in 0..300 {
                let command = |_| UnitCommand {
                    attack: !special && tick == 0,
                    special: special && tick == 0,
                    ..Default::default()
                };
                reference.run(1, command);
                native.run(1, command);
                assert_eq!(
                    reference.battle.digest(),
                    native.battle.digest(),
                    "{fighter} tick {tick}"
                );
                for (a, b) in reference
                    .battle
                    .projectiles()
                    .iter()
                    .zip(native.battle.projectiles())
                {
                    assert_eq!(a.placement_between(0.5), b.placement_between(0.5));
                    flight += usize::from(matches!(a.name.as_str(), "bombs" | "drones"));
                    blast |= a.name.starts_with("ground_blast");
                }
            }
            assert!(
                flight > 1 && blast,
                "{fighter}: {flight} bomb steps, blast={blast}"
            );
        }
    }
}

#[test]
fn a_fighter_lifts_the_ally_it_aims_at_onto_it() {
    for library in libraries() {
        let mut rules = BattleRules::compile(library, library.rules.keys().next().unwrap()).unwrap();
        assert!(rules.optimize_unit_updates());
        let rules = std::sync::Arc::new(rules);
        for fighter in ["pl0d00", "pl0d01", "pl0d04", "pl0d05"] {
            let mut battle = battle(library);
            let mut native = Battle::new(rules.clone(), battle.arena().clone());
            let mut spawner = Spawner::new(library);
            let mut deploy = |battle: &mut Battle| {
                let carrier = spawner.spawn(battle, &id(fighter));
                let ally = spawner.spawn(battle, &id(TARGET));
                let ally = UnitSpawn {
                    position: ally.position + Vec3::Z * 250.0,
                    ..ally
                };
                [carrier, ally].map(|unit| battle.spawn(unit).expect("a borg that starts"))
            };
            let [carrier, ally] = deploy(&mut battle);
            assert_eq!(deploy(&mut native), [carrier, ally]);
            let command = |unit: UnitId| UnitCommand {
                ally_target: unit == carrier,
                // It walks under the rings.
                stick: if unit == ally {
                    Vec2::NEG_Y * 0.5
                } else {
                    Vec2::ZERO
                },
                ..UnitCommand::default()
            };
            let mut highest = f32::MIN;
            for tick in 0..LIFT_TICKS {
                battle.advance(command).expect("no script fails");
                native.advance(command).unwrap();
                assert_eq!(battle.digest(), native.digest(), "{fighter} lift tick {tick}");
                let [below, above] =
                    [carrier, ally].map(|unit| battle.unit(unit).expect("a unit").state().position.y);
                highest = highest.max(above - below);
            }
            assert!(highest > 0.0, "{fighter} {highest}");
        }
    }
}
