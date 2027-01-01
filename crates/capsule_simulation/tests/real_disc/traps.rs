//! What holds, ties, moves or stops the units it meets, and what only goes off later.

use std::collections::BTreeSet;

use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::Projectile;
use capsule_simulation::input::UnitCommand;
use glam::{Vec2, Vec3, Vec3Swizzles};

use crate::duel::{Duel, attack_every};
use crate::shooting::{LONGEST_TICKS, SHOOTER, SHOT, Shot, range, shoot, shooter_of};
use crate::support::{Spawner, WALK_TILT, battle, libraries, spawn};

/// Distance the shots leave from.
const FAR: f32 = 900.0;
/// Distance from which what is shot at a unit that floats comes at the front of its wave.
const AHEAD: f32 = 2000.0;
/// Distance of a unit that a box falls short of.
const BEYOND_THE_BOX: f32 = 2000.0;
/// Ticks enough for a box to leave and to be on the floor.
const BOX_FLIGHT_TICKS: u32 = 200;
/// Ticks enough for a unit that shoots all the time to break a box.
const LONGEST_SIEGE_TICKS: u32 = 3_000;
/// Half of the side of the smallest box that has fallen, and how far a unit that walks into it pushes it at most.
const BOX_BREADTH: f32 = 150.0;
const BOX_SHIFT: f32 = 50.0;
/// Ticks enough to walk past where a box is.
const LONGEST_WALK_TICKS: u32 = 300;
/// How high above a box a unit is let go, and the ticks it takes to land.
const FALL_HEIGHT: f32 = 700.0;
const LANDING_TICKS: u32 = 120;
/// Distance a unit cannot avoid anything from.
const NEAR: f32 = 400.0;
/// Length of a rope that ties a unit, and what a unit walks in a tick at most.
const ROPE_LENGTH: f32 = 600.0;
const STEP: f32 = 30.0;
/// A glow and a flash.
const PIECES_AT_AN_END: usize = 2;
/// Ticks the ends of a wire are still seen for once it is over, three quarters as much at each one.
const AFTERGLOW_TICKS: usize = 17;
/// Ticks a ball stays around its unit, with those its shot takes.
const BALL_TICKS: u32 = 1_250;
/// Ticks a sword keeps its power for.
const POWER_TICKS: u32 = 300;
/// Bubbles that leave such a ball.
const FREED_BUBBLES: usize = 32;
/// Distance a unit strikes from.
const HAND_TO_HAND: f32 = 200.0;
/// Hands of a borg that throws them all together.
const HANDS: usize = 4;
/// Fists a borg throws.
const FISTS: usize = 2;
/// Ticks from a ring of a gale to the next one.
const RING_PERIOD: usize = 10;
/// Ticks between two presses of a button, and the ones after which it is left alone.
const PRESS_PERIOD: u32 = 5;
const LAST_PRESS_TICK: u32 = 200;
/// Ticks a unit walks for before it lays its wire anew.
const WALK_TICKS: u32 = 60;
/// Time that is enough for a weapon to start to gather, and for what its button does first to end.
const CHARGE_MARGIN_TICKS: u32 = 100;

/// Shoots once, then gives how far from each other the units are and what flies in each tick.
fn meet(library: &ContentLibrary, shot: Shot<'_>, distance: f32) -> Vec<(f32, Vec<Projectile>)> {
    let mut duel = range(library, shot, distance);
    duel.run(1, attack_every(1));
    let mut ticks = Vec::new();
    while ticks.len() < LONGEST_TICKS as usize {
        duel.run(1, |_| UnitCommand::default());
        ticks.push((gap(&duel), duel.battle.projectiles().to_vec()));
    }
    ticks
}

/// Presses the special button once.
fn press_special(duel: &mut Duel) {
    duel.run(1, |_| UnitCommand {
        special: true,
        ..UnitCommand::default()
    });
}

fn gap(duel: &Duel) -> f32 {
    let [fighter, victim] = [duel.fighter, duel.victim].map(|unit| duel.state(unit).position);
    fighter.xz().distance(victim.xz())
}

/// The shot, tick after tick, from the one it leaves in to the one it goes in.
fn flown(ticks: Vec<Vec<Projectile>>) -> Vec<Projectile> {
    let shot = |things: Vec<Projectile>| things.into_iter().find(|thing| thing.name == SHOT);
    let shots = ticks.into_iter().map(shot).skip_while(Option::is_none);
    shots.map_while(|shot| shot).collect()
}

#[test]
fn a_box_grows_then_falls_and_stays_on_the_floor() {
    for library in libraries() {
        for borg in ["pl0402", "pl0408"] {
            let floor = range(library, Shot(borg, "special"), FAR).battle;
            let (_, ticks) = shoot(library, Shot(borg, "special"), FAR);
            let flown = flown(ticks);
            let (first, last) = (&flown[0], flown.last().expect("a box"));
            let [small, large] = [first, last].map(|shot| shot.placement_between(1.0).matrix3.determinant());
            assert!(small < large, "{borg}: {small} {large}");
            assert!(flown.len() > 600, "{borg}");
            let floor = floor
                .arena()
                .floor_at(last.position.x, last.position.z, last.position.y);
            let height = last.position.y - floor.height;
            assert!(height > 0.0, "{borg}: {height}");
            let rest = flown
                .iter()
                .rev()
                .take_while(|shot| shot.position == last.position);
            assert!(rest.count() > 500, "{borg}");
        }
    }
}

/// A box that has fallen between two units that cannot see each other well, and what the other one is.
fn fallen_box(library: &ContentLibrary) -> Duel {
    let ground = battle(library);
    let id = SHOOTER.parse().expect("a valid name");
    let mut spawner = Spawner::new(library);
    let boxer = shooter_of(library, Shot("pl0402", "special"));
    let boxer = spawner.spawn_borg(&ground, &id, boxer);
    let other = spawner.spawn_borg(&ground, &id, library.borgs[&id].clone());
    let mut duel = Duel::against(ground, boxer, other, BEYOND_THE_BOX);
    duel.run(1, attack_every(1));
    duel.run(BOX_FLIGHT_TICKS, |_| UnitCommand::default());
    let first = the_box(&duel).position;
    duel.run(1, |_| UnitCommand::default());
    assert_eq!(the_box(&duel).position, first);
    duel
}

fn boxes(duel: &Duel) -> impl Iterator<Item = &Projectile> {
    let things = duel.battle.projectiles().iter();
    things.filter(|thing| thing.name == SHOT && thing.owner == duel.fighter)
}

fn the_box(duel: &Duel) -> &Projectile {
    boxes(duel).next().expect("a box")
}

/// Lets the other unit shoot at the box, and gives what is left of it after each tick until it breaks.
fn break_box(duel: &mut Duel) -> Vec<f32> {
    let shooter = duel.victim;
    let mut left = Vec::new();
    for tick in 0..LONGEST_SIEGE_TICKS {
        let commands = |unit| {
            if unit == shooter {
                attack_every(PRESS_PERIOD)(tick)
            } else {
                UnitCommand::default()
            }
        };
        duel.battle.advance(commands).expect("no script fails");
        match boxes(duel).next().and_then(Projectile::health) {
            Some(health) => left.push(health),
            None => return left,
        }
    }
    panic!("the box resists: {:?}", left.last());
}

#[test]
fn a_box_stops_the_shots_until_they_break_it() {
    for library in libraries() {
        let mut duel = fallen_box(library);
        let safe = duel.state(duel.fighter).health;
        let left = break_box(&mut duel);
        assert!(left.windows(2).all(|pair| pair[1] <= pair[0]), "{left:?}");
        assert!(left[0] > left[left.len() - 1], "{left:?}");
        assert_eq!(duel.state(duel.fighter).health, safe);
    }
}

#[test]
fn a_unit_stands_on_a_box_until_it_breaks() {
    for library in libraries() {
        let mut duel = fallen_box(library);
        let middle = the_box(&duel).position;
        let id = SHOOTER.parse().expect("a valid name");
        let mut faller = spawn(library, &mut duel.battle, &id);
        faller.team = 1;
        faller.position = middle + Vec3::Y * FALL_HEIGHT;
        let faller = duel.battle.spawn(faller).expect("a borg that starts");
        duel.run(LANDING_TICKS, |_| UnitCommand::default());
        let floor = duel.battle.arena().floor_at(middle.x, middle.z, middle.y).height;
        let state = duel.state(faller);
        assert!(state.grounded, "{}", state.body.action);
        assert!(state.position.y > middle.y, "{} {middle}", state.position);
        break_box(&mut duel);
        duel.run(LANDING_TICKS, |_| UnitCommand::default());
        let height = duel.state(faller).position.y - floor;
        assert!(height.abs() < 1.0, "{height}");
    }
}

#[test]
fn a_unit_does_not_go_through_a_box() {
    for library in libraries() {
        let mut duel = fallen_box(library);
        let middle = the_box(&duel).position.xz();
        let mut nearest = f32::MAX;
        for _ in 0..LONGEST_WALK_TICKS {
            duel.run(1, |_| UnitCommand {
                stick: Vec2::Y * WALK_TILT,
                ..UnitCommand::default()
            });
            nearest = nearest.min(duel.state(duel.fighter).position.xz().distance(middle));
        }
        assert!(nearest > BOX_BREADTH, "{nearest}");
        let shift = the_box(&duel).position.xz().distance(middle);
        assert!(shift < BOX_SHIFT, "{shift}");
    }
}

#[test]
fn a_claw_at_the_end_of_a_rope_brings_both_units_together_and_comes_back() {
    for library in libraries() {
        for (borg, name) in [("pl0201", "special"), ("pl0809", "special_charged")] {
            let ticks = meet(library, Shot(borg, name), FAR);
            let nearest = ticks.iter().map(|(gap, _)| *gap).fold(f32::MAX, f32::min);
            assert!(nearest < FAR * 0.7, "{borg}: {nearest}");
            let (_, left) = ticks.last().expect("a tick");
            assert!(left.is_empty(), "{borg}: {left:?}");
        }
    }
}

#[test]
fn a_claw_lets_its_prey_go_when_its_unit_asks_again() {
    let holds = |duel: &Duel| {
        let mut things = duel.battle.projectiles().iter();
        things.any(|thing| thing.held_unit() == Some(duel.victim))
    };
    for library in libraries() {
        let held_ticks = |asks_again: bool| {
            let mut duel = Duel::new(library, &"pl0201".parse().expect("a valid name"), FAR);
            press_special(&mut duel);
            let catches = (0..LONGEST_TICKS).any(|_| {
                duel.run(1, |_| UnitCommand::default());
                holds(&duel)
            });
            assert!(catches);
            let ticks = (0..LONGEST_TICKS).take_while(|tick| {
                duel.run(1, |_| UnitCommand {
                    special: asks_again && tick % PRESS_PERIOD == 0,
                    ..UnitCommand::default()
                });
                holds(&duel)
            });
            ticks.count()
        };
        let (left_alone, asked) = (held_ticks(false), held_ticks(true));
        assert!(asked < left_alone, "{asked} {left_alone}");
    }
}

#[test]
fn a_rope_keeps_a_unit_near_the_place_where_it_was_struck() {
    let walk = |library, shoots: bool| {
        let mut duel = range(library, Shot("pl000b", "special"), NEAR);
        duel.run(1, |_| UnitCommand {
            attack: shoots,
            ..UnitCommand::default()
        });
        duel.run(60, |_| UnitCommand::default());
        let victim = duel.victim;
        let start = duel.state(victim).position;
        let command = |unit| UnitCommand {
            stick: if unit == victim {
                Vec2::Y * WALK_TILT
            } else {
                Vec2::ZERO
            },
            ..UnitCommand::default()
        };
        for _ in 0..90 {
            duel.battle.advance(command).expect("no script fails");
        }
        duel.state(victim).position.distance(start)
    };
    for library in libraries() {
        let (free, tied) = (walk(library, false), walk(library, true));
        assert!(
            tied < ROPE_LENGTH + STEP && free > ROPE_LENGTH + STEP,
            "{tied} {free}"
        );
    }
}

#[test]
fn a_gale_pushes_a_unit_away() {
    for library in libraries() {
        let ticks = meet(library, Shot("pl0b03", "gale"), NEAR);
        let farthest = ticks.iter().map(|(gap, _)| *gap).fold(0.0, f32::max);
        assert!(farthest > NEAR * 1.2, "{farthest}");
    }
}

/// Ticks in which the rings of a gale appear.
fn ring_ticks(duel: &mut Duel) -> Vec<usize> {
    let mut before = 0;
    let mut starts = Vec::new();
    for tick in 0..LONGEST_TICKS as usize {
        duel.run(1, |_| UnitCommand::default());
        let effects = duel.battle.effects().iter();
        let rings = effects
            .filter(|effect| effect.id.as_str() == "gale_rings")
            .count();
        if rings > before {
            starts.push(tick);
        }
        before = rings;
    }
    starts
}

#[test]
fn a_gale_blows_ring_after_ring_for_as_long_as_its_sequence_feeds_it() {
    for library in libraries() {
        let mut alone = range(library, Shot("pl0b03", "gale"), NEAR);
        alone.run(1, attack_every(1));
        let alone = ring_ticks(&mut alone);
        let id = "pl0b03".parse().expect("a valid name");
        let mut duel = Duel::new(library, &id, NEAR);
        let charge = library.borgs[&id].weapons[SHOT].charge;
        let charge = charge.expect("a shot that gathers") as u32;
        duel.run(charge + CHARGE_MARGIN_TICKS, |_| UnitCommand {
            attack: true,
            ..UnitCommand::default()
        });
        let start = gap(&duel);
        let fed = ring_ticks(&mut duel);
        assert!(gap(&duel) > start * 1.2, "{start} {}", gap(&duel));
        for rings in [&alone, &fed] {
            assert!(!rings.is_empty());
            assert!(
                rings.windows(2).all(|pair| pair[1] - pair[0] == RING_PERIOD),
                "{rings:?}"
            );
        }
        assert!(fed.len() > alone.len(), "{alone:?} {fed:?}");
    }
}

#[test]
fn a_wave_breaks_under_the_shots_it_meets() {
    for library in libraries() {
        let rider = "pl0602_as_pl0603".parse().expect("a valid name");
        let shooter = SHOOTER.parse().expect("a valid name");
        // How long the wave lasts, and whether it leaves shards.
        let [whole, broken] = [false, true].map(|shoots| {
            let ground = battle(library);
            let mut spawner = Spawner::new(library);
            let fighter = spawner.spawn_borg(&ground, &rider, library.borgs[&rider].clone());
            let other = shooter_of(library, Shot("pl0104", "shot"));
            let other = spawner.spawn_borg(&ground, &shooter, other);
            let mut duel = Duel::against(ground, fighter, other, AHEAD);
            let (fighter, other) = (duel.fighter, duel.victim);
            let mut ticks = 0;
            let mut has_shards = false;
            for tick in 0..LONGEST_TICKS {
                let command = |unit| UnitCommand {
                    special: unit == fighter && tick == 0,
                    attack: unit == other && shoots && tick.is_multiple_of(PRESS_PERIOD),
                    ..UnitCommand::default()
                };
                duel.battle.advance(command).expect("no script fails");
                let mut things = duel.battle.projectiles().iter();
                let is_wave = |thing: &Projectile| thing.owner == fighter && thing.name == "special";
                ticks += u32::from(things.any(is_wave));
                let mut effects = duel.battle.effects().iter();
                has_shards |= effects.any(|effect| effect.id.as_str() == "spell_shards");
            }
            (ticks, has_shards)
        });
        assert!(whole.0 > broken.0 && broken.0 > 0, "{whole:?} {broken:?}");
        assert_eq!((whole.1, broken.1), (false, true));
    }
}

#[test]
fn a_magnet_pulls_a_unit_to_the_hand_of_its_own() {
    for library in libraries() {
        for borg in ["pl0405", "pl0409"] {
            let mut duel = Duel::new(library, &borg.parse().expect("a valid name"), FAR);
            press_special(&mut duel);
            let mut nearest = f32::MAX;
            for _ in 0..LONGEST_TICKS {
                duel.run(1, |_| UnitCommand::default());
                nearest = nearest.min(gap(&duel));
            }
            assert!(nearest < FAR / 2.0, "{borg}: {nearest}");
            let left = duel.battle.projectiles();
            assert!(left.is_empty(), "{borg}: {left:?}");
        }
    }
}

#[test]
fn a_grab_shocks_at_both_its_ends_and_spares_its_own_unit() {
    for library in libraries() {
        let mut duel = range(library, Shot("pl0404", "special"), NEAR);
        let units = [duel.fighter, duel.victim];
        let before = units.map(|unit| duel.state(unit).health);
        duel.run(1, attack_every(1));
        let mut places = Vec::new();
        for _ in 0..LONGEST_TICKS {
            duel.run(1, |_| UnitCommand::default());
            let mut things = duel.battle.projectiles().iter();
            let grab = things.find(|thing| thing.held_unit() == Some(duel.victim));
            places.extend(grab.map(|grab| grab.position));
        }
        let after = units.map(|unit| duel.state(unit).health);
        assert!(
            after[0] == before[0] && after[1] < before[1],
            "{before:?} {after:?}"
        );
        let jumps = places
            .windows(2)
            .filter(|pair| pair[0].distance(pair[1]) > NEAR / 2.0);
        assert!(jumps.count() > 1, "{places:?}");
        assert!(duel.battle.projectiles().is_empty());
    }
}

#[test]
fn mines_leave_together_and_explode_when_their_time_is_over() {
    for library in libraries() {
        let (_, ticks) = shoot(library, Shot("pl0403", "special"), FAR);
        let is_mine = |thing: &&Projectile| thing.name == SHOT || thing.name.starts_with("special_with_");
        let count = |things: &Vec<Projectile>| things.iter().filter(is_mine).count();
        assert_eq!(ticks.iter().map(count).max(), Some(4));
        let bursts =
            |things: &Vec<Projectile>| things.iter().any(|thing| thing.name.starts_with("explosion"));
        let burst = ticks.iter().position(bursts).expect("an explosion");
        assert!(count(&ticks[burst]) < 4);
        assert_eq!(count(ticks.last().expect("a tick")), 0);
    }
}

#[test]
fn a_ball_comes_down_on_its_target_or_splits_near_it() {
    let balls = [
        ("pl0000", "special", false),
        ("pl000a", "special", false),
        ("pl0102", "special", false),
        ("pl0101", "special_charged", true),
    ];
    for library in libraries() {
        for (borg, name, splits) in balls {
            let (lost, ticks) = shoot(library, Shot(borg, name), FAR);
            let is_piece = |thing: &Projectile| thing.name.starts_with("scatter");
            assert_eq!(ticks.iter().flatten().any(is_piece), splits, "{borg}");
            assert!(flown(ticks).len() > 1, "{borg}");
            assert!(lost > 0.0, "{borg}");
        }
    }
}

#[test]
fn a_top_goes_back_along_its_string() {
    for library in libraries() {
        for borg in ["pl0307", "pl030d"] {
            let id = borg.parse().expect("a valid name");
            let mut duel = Duel::new(library, &id, FAR);
            duel.run(1, |_| UnitCommand {
                special: true,
                ..UnitCommand::default()
            });
            let mut distances = Vec::new();
            for _ in 0..LONGEST_TICKS {
                duel.run(1, |_| UnitCommand::default());
                let from = duel.state(duel.fighter).position;
                let top = duel
                    .battle
                    .projectiles()
                    .iter()
                    .find(|thing| thing.name == "special");
                distances.push(top.map(|top| top.position.distance(from)));
            }
            let flown: Vec<_> = distances.iter().flatten().copied().collect();
            let farthest = flown.iter().copied().fold(0.0, f32::max);
            assert!(farthest > NEAR, "{borg}: {farthest}");
            assert!(
                flown.last().is_some_and(|&last| last < farthest / 2.0),
                "{borg}: {flown:?}"
            );
            assert_eq!(distances.last(), Some(&None), "{borg}");
        }
    }
}

/// A wire borg that charges its shot once it has laid its wire as often as asked, one step aside each time.
fn wire_duel(library: &ContentLibrary, posts: usize) -> Duel {
    let id = "pl0103".parse().expect("a valid name");
    let charge = library.borgs[&id].weapons[SHOT].charge;
    let mut duel = Duel::new(library, &id, FAR);
    for _ in 0..posts {
        press_special(&mut duel);
        duel.run(WALK_TICKS, |_| UnitCommand {
            stick: Vec2::X * WALK_TILT,
            ..UnitCommand::default()
        });
    }
    let charge = charge.expect("a shot that gathers") as u32;
    duel.run(charge + CHARGE_MARGIN_TICKS, |_| UnitCommand {
        attack: true,
        ..UnitCommand::default()
    });
    duel
}

fn is_there(duel: &Duel, name: &str) -> bool {
    duel.battle.projectiles().iter().any(|thing| thing.name == name)
}

#[test]
fn floating_bomb_motion_and_colour_match_through_the_fuse() {
    for library in libraries() {
        let [mut reference, mut native] = Duel::scripted_and_native(library, &"pl0f05".parse().unwrap(), FAR);
        let mut coloured = 0;
        for tick in 0..390 {
            let command = |_| UnitCommand {
                jump: tick < 20,
                attack: tick == 26,
                ..Default::default()
            };
            reference.run(1, command);
            native.run(1, command);
            assert_eq!(
                reference.battle.digest(),
                native.battle.digest(),
                "bomb tick {tick}"
            );
            for (a, b) in reference
                .battle
                .projectiles()
                .iter()
                .zip(native.battle.projectiles())
            {
                let shown: Vec<_> = a.pieces(0.5).collect();
                coloured += usize::from(shown.iter().any(|piece| piece.moment.is_some()));
                assert_eq!(shown, b.pieces(0.5).collect::<Vec<_>>(), "bomb tick {tick}");
            }
        }
        assert!(coloured >= 300 && !is_there(&native, "shot"));
    }
}

#[test]
fn a_moving_wire_matches_the_script_through_renewal_and_release() {
    for library in libraries() {
        let id = "pl0103".parse().unwrap();
        let [mut reference, mut native] = Duel::scripted_and_native(library, &id, FAR);
        let walk = 2 * (WALK_TICKS + 1);
        let release = walk + library.borgs[&id].weapons[SHOT].charge.unwrap() as u32 + CHARGE_MARGIN_TICKS;
        let mut bent = false;
        for tick in 0..release + 180 {
            let command = |_| UnitCommand {
                special: tick == 0 || tick == WALK_TICKS + 1,
                stick: if tick < walk && tick % (WALK_TICKS + 1) != 0 {
                    Vec2::X * WALK_TILT
                } else {
                    Vec2::ZERO
                },
                attack: (walk..release).contains(&tick),
                ..Default::default()
            };
            reference.run(1, command);
            native.run(1, command);
            assert_eq!(
                reference.battle.digest(),
                native.battle.digest(),
                "wire tick {tick}"
            );
            let wire = |d: &Duel| {
                d.battle
                    .projectiles()
                    .iter()
                    .find(|p| p.name == "wire")
                    .and_then(|p| p.link(1.))
                    .map(|(_, stretches)| stretches)
            };
            let expected = wire(&reference);
            bent |= expected.as_ref().is_some_and(|stretches| stretches.len() > 1);
            assert_eq!(wire(&native), expected, "wire geometry at tick {tick}");
        }
        assert!(bent && !is_there(&native, "wire"));
    }
}

#[test]
fn a_wire_pulls_its_prey_back_to_where_it_starts() {
    for library in libraries() {
        let mut duel = wire_duel(library, 2);
        let post = duel
            .battle
            .projectiles()
            .iter()
            .find(|thing| thing.name == "wire_post_0");
        let post = post.expect("the start of the wire").position;
        let wire = duel
            .battle
            .projectiles()
            .iter()
            .find(|thing| thing.name == "wire");
        let wire = wire.expect("the wire");
        let (_, stretches) = wire.link(1.0).expect("what is seen of it");
        assert_eq!(
            wire.link_ends(1.0).count(),
            PIECES_AT_AN_END * (stretches.len() + 1)
        );
        let shots = |duel: &Duel| duel.state(duel.fighter).ammunition["special"].count;
        let full = library.borgs[&"pl0103".parse().expect("a valid name")].ammunition["special"].initial;
        assert_eq!(shots(&duel), full - 2);
        let mut nearest = f32::MAX;
        let mut glows = 0;
        for _ in 0..LONGEST_TICKS {
            duel.run(1, |_| UnitCommand::default());
            assert!(!is_there(&duel, "claw"));
            if !is_there(&duel, "wire") {
                glows += duel.battle.afterglows().len().min(1);
            }
            let prey = duel.state(duel.victim).position;
            nearest = nearest.min(prey.xz().distance(post.xz()));
        }
        assert!(nearest < NEAR / 2.0, "{nearest}");
        assert!(!is_there(&duel, "wire") && !is_there(&duel, "wire_post_0"));
        assert_eq!(shots(&duel), full);
        assert_eq!(glows, AFTERGLOW_TICKS);
    }
}

#[test]
fn a_claw_without_a_wire_flies_alone() {
    for library in libraries() {
        let mut duel = wire_duel(library, 0);
        let mut has_flown = false;
        for _ in 0..LONGEST_TICKS {
            duel.run(1, |_| UnitCommand::default());
            has_flown |= is_there(&duel, "claw");
            assert!(!is_there(&duel, "wire"));
        }
        assert!(has_flown);
        assert!(!is_there(&duel, "claw"));
    }
}

#[test]
fn a_wire_is_bent_no_more_once_its_end_is_thrown() {
    for library in libraries() {
        let mut duel = wire_duel(library, 2);
        let left = |duel: &Duel| duel.state(duel.fighter).ammunition["special"].count;
        let is_thrown = |duel: &Duel| {
            let mut things = duel.battle.projectiles().iter();
            let end = things
                .find(|thing| thing.name == "wire")
                .map(|wire| wire.position);
            let place = duel.state(duel.fighter).position;
            end.is_some_and(|end| end.xz().distance(place.xz()) > HAND_TO_HAND)
        };
        let throws = (0..LONGEST_TICKS).any(|_| {
            duel.run(1, |_| UnitCommand::default());
            is_thrown(&duel)
        });
        assert!(throws);
        let bends = left(&duel);
        for tick in 0..LONGEST_TICKS {
            duel.run(1, |_| UnitCommand {
                special: tick % PRESS_PERIOD == 0,
                ..UnitCommand::default()
            });
            if !is_there(&duel, "wire") {
                break;
            }
            assert_eq!(left(&duel), bends, "{tick}");
        }
    }
}

#[test]
fn a_wire_is_laid_while_a_claw_flies_alone() {
    for library in libraries() {
        let mut duel = wire_duel(library, 0);
        let mut has_both = false;
        for tick in 0..LONGEST_TICKS {
            let special = is_there(&duel, "claw") && tick % PRESS_PERIOD == 0;
            duel.run(1, |_| UnitCommand {
                special,
                ..UnitCommand::default()
            });
            has_both |= is_there(&duel, "claw") && is_there(&duel, "wire");
        }
        assert!(has_both);
    }
}

#[test]
fn a_unit_goes_back_along_its_wire_once_it_presses_twice() {
    for library in libraries() {
        let id = "pl0301".parse().expect("a valid name");
        let mut duel = Duel::new(library, &id, FAR);
        let start = duel.state(duel.fighter).position;
        press_special(&mut duel);
        duel.run(WALK_TICKS, |_| UnitCommand {
            stick: Vec2::X * WALK_TILT,
            ..UnitCommand::default()
        });
        assert!(is_there(&duel, "wire"));
        let away = duel.state(duel.fighter).position.distance(start);
        press_special(&mut duel);
        duel.run(2, |_| UnitCommand::default());
        press_special(&mut duel);
        duel.run(CHARGE_MARGIN_TICKS, |_| UnitCommand::default());
        let left = duel.state(duel.fighter).position.distance(start);
        assert!(left < away / 2.0, "{away} {left}");
        assert!(!is_there(&duel, "wire"));
    }
}

#[test]
fn a_puppet_is_called_then_strikes_its_target_and_comes_back() {
    for library in libraries() {
        let borg = "pl0801".parse().expect("a valid name");
        let mut duel = Duel::new(library, &borg, FAR);
        let rounds = |duel: &Duel| duel.state(duel.fighter).ammunition["special"].count;
        let (full, health) = (rounds(&duel), duel.state(duel.victim).health);
        duel.run(1, |_| UnitCommand {
            special: true,
            ..UnitCommand::default()
        });
        let mut places = Vec::new();
        for _ in 0..LONGEST_TICKS {
            duel.run(1, |_| UnitCommand::default());
            places.extend(duel.battle.projectiles().iter().map(|puppet| puppet.position));
        }
        let target = duel.state(duel.victim).position;
        let nearest = places.iter().map(|place| place.distance(target));
        assert!(nearest.fold(f32::MAX, f32::min) < NEAR, "{places:?}");
        assert!(duel.state(duel.victim).health < health);
        assert_eq!(rounds(&duel), full);
    }
}

#[test]
fn bubbles_rise_in_a_ball_then_fly_away_from_it() {
    for library in libraries() {
        let mut duel = range(library, Shot("pl0805", "special"), FAR);
        duel.run(1, attack_every(1));
        let (mut held, mut freed) = (0, 0);
        for _ in 0..BALL_TICKS {
            duel.run(1, |_| UnitCommand::default());
            let bubbles = |name: &str| {
                let things = duel.battle.projectiles().iter();
                things.filter(|thing| thing.name == name).count()
            };
            held = held.max(bubbles("held_bubble_0"));
            freed = freed.max(bubbles("freed_bubble_0"));
        }
        assert!((1..FREED_BUBBLES).contains(&held), "{held}");
        assert_eq!(freed, FREED_BUBBLES);
        assert!(duel.battle.projectiles().is_empty());
    }
}

#[test]
fn a_powerful_sword_shines_until_its_power_is_over() {
    for library in libraries() {
        let id = "pl0706".parse().expect("a valid name");
        let mut duel = Duel::new(library, &id, FAR);
        duel.run(1, |_| UnitCommand {
            special: true,
            ..UnitCommand::default()
        });
        let mut lit = 0;
        for _ in 0..LONGEST_TICKS {
            duel.run(1, |_| UnitCommand::default());
            lit += u32::from(is_there(&duel, "power_blade"));
        }
        assert!((POWER_TICKS..LONGEST_TICKS).contains(&lit), "{lit}");
        assert!(duel.battle.projectiles().is_empty());
    }
}

#[test]
fn hands_leave_their_arms_at_the_end_of_strikes_and_give_shots_back() {
    for library in libraries() {
        let id = "pl0404".parse().expect("a valid name");
        let mut duel = Duel::new(library, &id, HAND_TO_HAND);
        let mut together = 0;
        let mut returned = 0;
        let mut before = 0_usize;
        for tick in 0..LONGEST_TICKS {
            duel.run(1, |_| UnitCommand {
                attack: tick < LAST_PRESS_TICK && tick % PRESS_PERIOD == 0,
                ..UnitCommand::default()
            });
            let shots = duel.battle.projectiles().iter();
            let away = shots.filter(|shot| shot.name.ends_with("_thrown_hand")).count();
            together = together.max(away);
            returned += before.saturating_sub(away);
            before = away;
        }
        assert_eq!(together, HANDS);
        assert_eq!(returned % HANDS, 0, "{returned}");
        assert_eq!(before, 0);
    }
}

#[test]
fn a_pillar_lifts_its_target_until_it_breaks() {
    for library in libraries() {
        let mut duel = range(library, Shot("pl0b01", "shot_charged"), FAR);
        let ground = duel.state(duel.victim).position.y;
        duel.run(1, attack_every(1));
        let mut highest = ground;
        let mut effects = BTreeSet::new();
        let mut lasted = 0;
        for _ in 0..LONGEST_TICKS {
            duel.run(1, |_| UnitCommand::default());
            highest = highest.max(duel.state(duel.victim).position.y);
            effects.extend(duel.battle.effects().iter().map(|effect| effect.id.to_string()));
            lasted += usize::from(!duel.battle.projectiles().is_empty());
        }
        assert!(highest > ground + 100.0, "{ground} {highest}");
        assert!((100..LONGEST_TICKS as usize).contains(&lasted), "{lasted}");
        for effect in ["pillar_burst", "pillar_ring", "pillar_drop", "pillar_shards"] {
            assert!(effects.contains(effect), "{effects:?}");
        }
    }
}

#[test]
fn fists_fly_during_a_strike_and_come_back() {
    for library in libraries() {
        for borg in ["pl0613", "pl0627"] {
            let id = borg.parse().expect("a valid name");
            let mut duel = Duel::new(library, &id, HAND_TO_HAND);
            let mut away = Vec::new();
            for tick in 0..LONGEST_TICKS {
                duel.run(1, |_| UnitCommand {
                    attack: tick == 0,
                    ..UnitCommand::default()
                });
                let fists = duel.battle.projectiles().iter();
                away.push(fists.filter(|fist| fist.name.starts_with("near_fists")).count());
            }
            assert_eq!(away.iter().max(), Some(&FISTS), "{borg}");
            assert_eq!(away.last(), Some(&0), "{borg}");
        }
    }
}
