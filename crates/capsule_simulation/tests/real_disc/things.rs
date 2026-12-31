//! What the borgs shoot does what its behaviour says, and leaves what it must behind.

use std::collections::BTreeMap;

use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::Projectile;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitPose;
use glam::Vec3;

use crate::duel::{Duel, attack_every};
use crate::shooting::{LONGEST_TICKS, SHOOTER, SHOT, Shot, range, shoot, shoot_once, shooter_of, soft_range};
use crate::support::{Spawner, battle, libraries, spawn};

/// Longer than what crosses the distance between the units with its stops takes.
const TICKS_TO_THE_VICTIM: usize = 60;
const TICKS_BETWEEN_SHOTS: u32 = 20;
/// How far what it has struck pushes something that has stopped in a tick, at most.
const NUDGE: f32 = 5.0;
/// Time after which a button held is a charged attack once it is released.
const CHARGE_TICKS: u32 = 240;

/// How many parts the unit that shoots shows.
fn held(duel: &Duel) -> usize {
    let fighter = duel.battle.unit(duel.fighter).expect("the unit that shoots");
    let UnitPose { pose, held_parts, .. } = fighter.pose();
    held_parts.len() + pose.copies().len()
}

/// How many ticks each projectile is there.
fn lifetimes(ticks: &[Vec<Projectile>]) -> BTreeMap<String, usize> {
    let mut lifetimes = BTreeMap::new();
    for shot in ticks.iter().flatten() {
        *lifetimes.entry(shot.name.to_string()).or_default() += 1;
    }
    lifetimes
}

/// Where something is as long as it stays where it is, for each time it stops.
///
/// What it has struck can still push it a little.
fn stays(ticks: &[Vec<Projectile>]) -> Vec<Vec<Vec3>> {
    let places: Vec<_> = ticks
        .iter()
        .flatten()
        .filter(|shot| shot.name == SHOT)
        .map(|shot| shot.position)
        .collect();
    places
        .chunk_by(|before, after| before.distance(*after) < NUDGE)
        .filter(|stay| stay.len() > 1)
        .map(<[_]>::to_vec)
        .collect()
}

/// Ticks something stays where it is after each of its movements, for those that it stops after.
fn stops(ticks: &[Vec<Projectile>]) -> Vec<usize> {
    stays(ticks).iter().map(|stay| stay.len() - 1).collect()
}

#[test]
fn the_shot_of_a_worm_leaves_a_wake_behind_it() {
    for library in libraries() {
        let borg = "pl050b".parse().expect("a valid name");
        let mut duel = Duel::new(library, &borg, 1200.0);
        let mut most = 0;
        for tick in 0..LONGEST_TICKS {
            duel.run(1, |_| UnitCommand {
                attack: tick == 0,
                ..UnitCommand::default()
            });
            let effects = duel.battle.effects().iter();
            most = most.max(effects.filter(|effect| effect.id.as_str() == "worm_wake").count());
        }
        assert!(most > 1, "{most}");
    }
}

/// Most of the projectiles with a name there are at once after one shot of a borg at a small target.
fn most_at_once(library: &ContentLibrary, borg: &str, name: &str) -> usize {
    let mut battle = battle(library);
    let [fighter, victim] =
        [borg, SHOOTER].map(|borg| spawn(library, &mut battle, &borg.parse().expect("a valid name")));
    let mut duel = Duel::against(battle, fighter, victim, 1200.0);
    let counts = (0..LONGEST_TICKS).map(|tick| {
        duel.run(1, |_| attack_every(LONGEST_TICKS)(tick));
        let shots = duel.battle.projectiles().iter();
        shots.filter(|shot| shot.name == name).count()
    });
    counts.max().unwrap_or_default()
}

#[test]
fn the_ray_of_a_dragon_makes_something_rise_where_it_meets_the_ground() {
    for library in libraries() {
        for borg in ["pl0503", "pl050f"] {
            let most = most_at_once(library, borg, "ground_blast_3");
            assert!(most > 1, "{borg}: {most}");
        }
        assert_eq!(most_at_once(library, "pl0504", "explosion_3"), 1);
    }
}

#[test]
fn a_flying_hand_explodes_where_it_strikes() {
    for library in libraries() {
        let (lost, ticks) = shoot(library, Shot("pl0400", SHOT), 1200.0);
        let lifetimes = lifetimes(&ticks);
        assert!(lost > 0.0);
        assert!(ticks.last().is_some_and(Vec::is_empty), "{lifetimes:?}");
        let expected = [
            ("explosion_1", 17),
            ("explosion_ring_0", 11),
            ("fading_ball_0", 31),
        ];
        for (name, count) in expected {
            assert_eq!(lifetimes.get(name), Some(&count), "{lifetimes:?}");
        }
    }
}

#[test]
fn a_drill_stops_and_goes_on_through_what_it_strikes() {
    for library in libraries() {
        let (lost, ticks) = shoot(library, Shot("pl0401", SHOT), 1200.0);
        let stops = stops(&ticks);
        assert!(lost > 0.0);
        assert!(
            !stops.is_empty() && stops.iter().all(|&ticks| ticks == 4),
            "{stops:?}"
        );
        // It goes on after what it strikes, which makes nothing explode.
        let lifetimes = lifetimes(&ticks);
        assert!(lifetimes[SHOT] > TICKS_TO_THE_VICTIM, "{lifetimes:?}");
        assert_eq!(lifetimes.get("explosion_1"), None, "{lifetimes:?}");
    }
}

#[test]
fn the_claws_that_leave_come_back_together() {
    for library in libraries() {
        let id: DefinitionId = "pl0400".parse().expect("a valid name");
        let mut duel = Duel::new(library, &id, 1200.0);
        let borg = &library.borgs[&id];
        let whole = held(&duel);
        assert_eq!(whole, borg.parts.len());
        let claws = borg.ammunition[SHOT].maximum as usize;
        let mut counts = vec![whole];
        for tick in 0..LONGEST_TICKS {
            // It loads its claws again once it has shot them all.
            let has_any = counts.iter().all(|&count| count > whole - claws);
            let command = if has_any {
                attack_every(TICKS_BETWEEN_SHOTS)(tick)
            } else {
                UnitCommand::default()
            };
            duel.run(1, |_| command);
            counts.push(held(&duel));
        }
        counts.dedup();
        let mut expected: Vec<_> = (whole - claws..=whole).rev().collect();
        expected.push(whole);
        assert_eq!(counts, expected);
    }
}

#[test]
fn the_hands_of_a_hammer_robot_strike_and_come_back() {
    for library in libraries() {
        let id: DefinitionId = "pl0403".parse().expect("a valid name");
        let mut duel = Duel::new(library, &id, 1200.0);
        let whole = held(&duel);
        let health = duel.state(duel.victim).health;
        let mut counts = vec![whole];
        for tick in 0..LONGEST_TICKS {
            duel.run(1, |_| attack_every(LONGEST_TICKS)(tick));
            counts.push(held(&duel));
        }
        let away = counts.iter().filter(|&&count| count < whole).count();
        counts.dedup();
        assert_eq!(counts, [whole, whole - 2, whole], "{away}");
        assert!(duel.state(duel.victim).health < health, "{away}");
        assert!(duel.battle.projectiles().is_empty());
        assert_eq!(duel.state(duel.fighter).ammunition[SHOT].count, 1);
    }
}

#[test]
fn a_fist_on_a_wire_stops_at_each_strike_and_comes_back() {
    for library in libraries() {
        // Whatever touches it pushes it even while it is stopped, the other fist too: here nothing does.
        let duel = soft_range(library, Shot("pl0613", "shot_charged"), 1200.0);
        let (lost, ticks) = shoot_once(duel);
        let stops = stops(&ticks);
        let lifetimes = lifetimes(&ticks);
        assert!(lost > 0.0);
        // Another strike while it is stopped makes it wait again.
        assert!(matches!(stops.first(), Some(8..16)), "{stops:?} {lifetimes:?}");
        // Only the end of its flight cuts one of them short.
        let short = stops.iter().filter(|&&ticks| ticks < 8).count();
        assert!(short <= 1, "{stops:?} {lifetimes:?}");
    }
}

#[test]
fn what_a_stopped_fist_touches_pushes_it() {
    for library in libraries() {
        let fist = Shot("pl0613", "shot_charged");
        // The two fists leave side by side, unless one of them leaves alone for a unit that pushes nothing.
        let [pushed, left_alone] = [range, soft_range].map(|range| {
            let (_, ticks) = shoot_once(range(library, fist, 1200.0));
            let stays = stays(&ticks);
            let first = stays.first().expect("a fist that stops");
            first[0].distance(first[first.len() - 1])
        });
        assert!(pushed > 0.0);
        assert_eq!(left_alone, 0.0);
    }
}

#[test]
fn a_swirl_is_turned_by_its_way_from_its_first_tick() {
    for library in libraries() {
        let mut ground = battle(library);
        let cat = spawn(library, &mut ground, &"pl0a04".parse().expect("a valid name"));
        let mut victim = cat.clone();
        victim.position += Vec3::X * 2000.0;
        let (_, ticks) = shoot_once(Duel::against(ground, cat, victim, 0.0));
        let swirl = ticks.iter().flatten().find(|shot| shot.name == SHOT);
        let swirl = swirl.expect("a swirl");
        let way = swirl.direction;
        let axes = swirl.placement_between(1.0).matrix3;
        let height = Vec3::new(way.y, way.z, way.x);
        assert!(way.x > 0.9, "{way}");
        assert!(axes.y_axis.dot(height.into()) > 0.9, "{axes}");
    }
}

#[test]
fn a_beam_gathers_before_it_strikes_and_explodes() {
    for library in libraries() {
        let (lost, ticks) = shoot(library, Shot("pl0600", "special"), 1200.0);
        let lifetimes = lifetimes(&ticks);
        assert!(lost > 0.0, "{lifetimes:?}");
        let names = [SHOT, "charge_flash_0", "charge_ray_0"].map(|name| lifetimes.get(name).copied());
        assert_eq!(names, [Some(25), Some(6), Some(11)], "{lifetimes:?}");
        assert!(lifetimes.contains_key("explosion_16"), "{lifetimes:?}");
    }
}

#[test]
fn a_drone_shoots_three_times_around_its_target_and_comes_back() {
    for library in libraries() {
        let (lost, ticks) = shoot(library, Shot("pl0609", "shot_charged"), 1200.0);
        let shots = ticks.iter().enumerate();
        let shots: Vec<_> = shots
            .filter(|(_, shots)| shots.iter().any(|shot| shot.name == "beam_48" && shot.ticks == 0))
            .map(|(tick, _)| tick)
            .collect();
        let lifetimes = lifetimes(&ticks);
        assert!(lost > 0.0, "{lifetimes:?}");
        // It glides, aims and rests between two shots.
        let pauses: Vec<_> = shots.windows(2).map(|pair| pair[1] - pair[0]).collect();
        assert_eq!(pauses, [60, 60], "{shots:?}");
        assert!(lifetimes[SHOT] < ticks.len() - 1, "{lifetimes:?}");
    }
}

#[test]
fn a_bomb_falls_and_a_blast_rises_where_it_stops() {
    for library in libraries() {
        let (_, ticks) = shoot(library, Shot("pl0620", "drones"), 1200.0);
        let lifetimes = lifetimes(&ticks);
        // It goes down from its unit at once.
        assert!(lifetimes[SHOT] < TICKS_TO_THE_VICTIM, "{lifetimes:?}");
        assert_eq!(lifetimes.get("ground_blast_1"), Some(&30), "{lifetimes:?}");
        assert_eq!(lifetimes.get("explosion_0"), None, "{lifetimes:?}");
    }
}

#[test]
fn a_wave_runs_along_the_ground_to_its_target() {
    for library in libraries() {
        let (lost, ticks) = shoot(library, Shot("pl0d04", "bombs"), 1200.0);
        let lifetimes = lifetimes(&ticks);
        assert!(lost > 0.0, "{lifetimes:?}");
        assert!(lifetimes["ground_wave_0"] > 30, "{lifetimes:?}");
        // Blasts rise one after the other on its way.
        assert!(lifetimes["ground_blast_0"] > 4 * 30, "{lifetimes:?}");
        assert!(ticks.last().is_some_and(Vec::is_empty), "{lifetimes:?}");
    }
}

#[test]
fn a_swing_apart_strikes_several_times() {
    for library in libraries() {
        let (lost, ticks) = shoot(library, Shot("pl061b", "wing_blades"), 300.0);
        let lifetimes = lifetimes(&ticks);
        assert!(lost > 0.0, "{lifetimes:?}");
        // It strikes in the tick it appears in, then for 45 others.
        assert_eq!(lifetimes[SHOT], 46, "{lifetimes:?}");
        let (_, ticks) = shoot(library, Shot("pl0308", "after_image"), 300.0);
        assert_eq!(self::lifetimes(&ticks)[SHOT], 1);
    }
}

#[test]
fn the_images_of_a_hidden_dash_strike_together() {
    for library in libraries() {
        let id: DefinitionId = "pl0308".parse().expect("a valid name");
        let mut duel = Duel::new(library, &id, 600.0);
        let special = |tick| UnitCommand {
            special: tick == 0,
            ..UnitCommand::default()
        };
        let mut counts = Vec::new();
        for tick in 0..LONGEST_TICKS {
            duel.run(1, |_| special(tick));
            counts.push(duel.battle.projectiles().len());
        }
        counts.dedup();
        // One is left behind in each tick of the dash, and all of them wait for the same moment.
        assert_eq!(counts, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 0]);
    }
}

/// The only thing there is with a name.
fn thing<'a>(duel: &'a Duel, name: &str) -> Option<&'a Projectile> {
    let mut things = duel.battle.projectiles().iter();
    things.find(|thing| thing.name == name)
}

#[test]
fn a_light_surrounds_the_phoenix_as_long_as_it_rushes_then_fades() {
    for library in libraries() {
        for borg in ["pl0502", "pl050e"] {
            let id: DefinitionId = borg.parse().expect("a valid name");
            let height = library.borgs[&id].body.height;
            let mut duel = Duel::new(library, &id, 1200.0);
            let mut lights = Vec::new();
            for tick in 0..LONGEST_TICKS {
                let command = UnitCommand {
                    attack: tick < CHARGE_TICKS,
                    ..UnitCommand::default()
                };
                duel.run(1, |_| command);
                let state = duel.state(duel.fighter);
                let sequence = state.body.sequence.name.clone().unwrap_or_default();
                let mut lit = duel.battle.projectiles().iter();
                let light = lit.find(|light| light.position.distance(state.position) < height);
                lights.push((sequence, light.map(|light| light.name.to_string())));
            }
            lights.retain(|(_, light)| light.is_some());
            lights.dedup();
            let [(rush, first), (fall, second)] = &lights[..] else {
                panic!("{borg}: {lights:?}");
            };
            assert_eq!([&rush[..], &fall[..]], ["near_0", "near_1"], "{borg}");
            assert_ne!(first, second, "{borg}");
        }
    }
}

#[test]
fn a_barrier_takes_the_strikes_until_it_breaks() {
    for library in libraries() {
        let mut ground = battle(library);
        let mut spawner = Spawner::new(library);
        let shooter = spawner.spawn(&mut ground, &SHOOTER.parse().expect("a valid name"));
        let girl = spawner.spawn(&mut ground, &"pl0302".parse().expect("a valid name"));
        let mut duel = Duel::against(ground, shooter, girl, 1200.0);
        let full = duel.state(duel.victim).health;
        let mut healths = Vec::new();
        for tick in 0..LONGEST_TICKS {
            let (fighter, has_barrier) = (duel.fighter, thing(&duel, "special").is_some());
            let command = |unit| UnitCommand {
                special: unit != fighter && tick == 0,
                attack: unit == fighter && has_barrier && tick % TICKS_BETWEEN_SHOTS == 0,
                ..UnitCommand::default()
            };
            duel.battle.advance(command).expect("no script fails");
            let health = thing(&duel, "special").and_then(|barrier| barrier.health());
            assert!(
                duel.state(duel.victim).health >= full || health.is_none(),
                "{healths:?}"
            );
            healths.push(health);
        }
        healths.dedup();
        assert_eq!(healths[..2], [None, Some(75.0)], "{healths:?}");
        assert_eq!(healths.last(), Some(&None), "{healths:?}");
        assert!(healths.len() > 4, "{healths:?}");
    }
}

#[test]
fn a_flying_hand_can_be_shot_down() {
    for library in libraries() {
        let ground = battle(library);
        let id = SHOOTER.parse().expect("a valid name");
        let mut spawner = Spawner::new(library);
        let thrower = spawner.spawn_borg(&ground, &id, shooter_of(library, Shot("pl0400", SHOT)));
        let shooter = spawner.spawn_borg(&ground, &id, library.borgs[&id].clone());
        let mut duel = Duel::against(ground, thrower, shooter, 2400.0);
        let mut names = BTreeMap::new();
        for tick in 0..LONGEST_TICKS {
            let thrower = duel.fighter;
            // One hand flies against several shots, for one of them is not enough.
            let ticks_between_shots = |unit| {
                if unit == thrower {
                    LONGEST_TICKS
                } else {
                    TICKS_BETWEEN_SHOTS
                }
            };
            duel.battle
                .advance(|unit| attack_every(ticks_between_shots(unit))(tick))
                .expect("no script fails");
            for thing in duel.battle.projectiles() {
                *names.entry(thing.name.to_string()).or_insert(0) += 1;
            }
        }
        // Its last ball shows that nothing has exploded.
        assert!(names.contains_key("puff_0"), "{names:?}");
        assert!(!names.contains_key("explosion_1"), "{names:?}");
    }
}

#[test]
fn the_rings_of_the_valkyries_reach_a_distant_target() {
    const CHARGE_TICKS: u32 = 100;
    for library in libraries() {
        for borg in ["pl0b00", "pl0b06"] {
            let mut duel = Duel::new(library, &borg.parse().expect("a valid name"), 1200.0);
            let held = UnitCommand {
                attack: true,
                ..UnitCommand::default()
            };
            duel.run(CHARGE_TICKS, |_| held);
            // A ring takes no hit points, unlike the shot that leaves when the button goes down.
            let is_struck = (0..LONGEST_TICKS).any(|_| {
                duel.run(1, |_| UnitCommand::default());
                let hits = duel.battle.hits();
                hits.iter().any(|hit| hit.is_shot && hit.strike.damage == 0.0)
            });
            assert!(is_struck, "{borg}");
        }
    }
}

#[test]
fn a_rolling_shell_goes_on_through_what_it_strikes() {
    for library in libraries() {
        let (lost, ticks) = shoot(library, Shot("pl0604", "shot_charged"), 1200.0);
        let stops = stops(&ticks);
        let lifetimes = lifetimes(&ticks);
        assert!(lost > 0.0);
        assert!(!stops.is_empty(), "{stops:?} {lifetimes:?}");
        assert!(lifetimes[SHOT] > TICKS_TO_THE_VICTIM, "{lifetimes:?}");
    }
}

#[test]
fn a_thrown_shield_comes_back_to_the_arm_of_the_knight() {
    for library in libraries() {
        let id: DefinitionId = "pl0200".parse().expect("a valid name");
        let mut duel = Duel::new(library, &id, 900.0);
        let whole = held(&duel);
        let health = duel.state(duel.victim).health;
        let special = |tick| UnitCommand {
            special: tick == 0,
            ..UnitCommand::default()
        };
        let mut counts = vec![whole];
        for tick in 0..LONGEST_TICKS {
            duel.run(1, |_| special(tick));
            counts.push(held(&duel));
        }
        let away = counts.iter().filter(|&&count| count < whole).count();
        counts.dedup();
        assert_eq!(counts, [whole, whole - 1, whole], "{away}");
        assert!(duel.state(duel.victim).health < health, "{away}");
        assert_eq!(duel.state(duel.fighter).ammunition["special"].count, 1);
    }
}
