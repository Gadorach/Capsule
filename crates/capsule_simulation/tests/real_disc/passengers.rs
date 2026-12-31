//! Units that stand on other ones.

use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_model::collision::{CollisionMesh, CollisionTriangle};
use capsule_simulation::arena::{Arena, ArenaSurfaces};
use capsule_simulation::battle::{Battle, UnitSpawn, Viewer};
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitId;
use glam::{Vec2, Vec3};

use crate::edges::{SIZE, ledge, level, surfaces};
use crate::support::{WALK_TILT, battle_in, libraries, spawn};

const SOLDIER: &str = "pl0615";
/// A borg whose special attack pushes it back and up.
const GUNMAN: &str = "pl0100";
/// A borg that walks, with a flat top.
const GIANT: &str = "pl0401";
/// A borg with the size of a man, which has a part others could stand on.
const HERO: &str = "pl0000";
/// Height the soldier falls from.
const FALL: f32 = 60.0;
const LANDING_TICKS: u32 = 120;
const WALKING_TICKS: u32 = 90;
const JUMPING_TICKS: u32 = 120;
/// Share of its height that the highest part of a ceiling leaves to a borg on another one.
const ROOM: f32 = 1.2;
/// How much lower a ceiling is for each unit of length from its highest part.
const ROOF_DROP: f32 = 0.4;
/// How far from the feet of a unit its dust is.
const NEARLY: f32 = 10.0;
/// How far the top of a borg goes from its place while it walks.
const SWAY: f32 = 30.0;
/// The borgs whose top holds what falls straight on it, with how high it is.
const FLAT_TOPS: [(&str, f32); 4] = [
    ("pl0401", 270.0),
    ("pl0606", 365.0),
    ("pl0609", 411.0),
    ("pl061f", 255.0),
];
/// Large borgs that what falls on them slides off.
const OTHER_TOPS: [&str; 2] = ["pl0504", "pl0600"];
/// Height it falls from there.
const HIGH_FALL: f32 = 800.0;

/// Where the parts of a unit that carry are.
fn platforms(battle: &Battle, unit: UnitId) -> Vec<Vec3> {
    let unit = battle.unit(unit).expect("a unit");
    let volumes = unit.profile().borg.carry_volumes.iter();
    volumes
        .map(|volume| {
            let joint = unit.pose().joint(volume.joint);
            joint.transform_point3(volume.centre.into())
        })
        .collect()
}

fn position(battle: &Battle, unit: UnitId) -> Vec3 {
    battle.unit(unit).expect("a unit").state().position
}

/// A borg with a soldier that has just fallen on the highest of its parts that carry, where nothing is in the way of the planes.
fn loaded(library: &ContentLibrary, id: &DefinitionId) -> (Battle, [UnitId; 2]) {
    loaded_with(library, id, SOLDIER)
}

/// The same battle with another borg on the first one.
fn loaded_with(library: &ContentLibrary, id: &DefinitionId, passenger: &str) -> (Battle, [UnitId; 2]) {
    loaded_in(library, ledge([0.0; 2]), id, passenger)
}

/// The same battle in an arena.
fn loaded_in(
    library: &ContentLibrary,
    arena: Arena,
    id: &DefinitionId,
    passenger: &str,
) -> (Battle, [UnitId; 2]) {
    let mut battle = battle_in(library, arena);
    let carrier = spawn(library, &mut battle, id);
    let team = carrier.team;
    let carrier = battle.spawn(carrier).expect("a borg that starts");
    for _ in 0..LANDING_TICKS {
        battle
            .advance(|_| UnitCommand::default())
            .expect("no script fails");
    }
    let platforms = platforms(&battle, carrier).into_iter();
    let top = platforms.max_by(|first, second| first.y.total_cmp(&second.y));
    let soldier = passenger.parse().expect("a valid name");
    let soldier = UnitSpawn {
        position: top.expect("a part that carries") + Vec3::Y * FALL,
        team,
        ..spawn(library, &mut battle, &soldier)
    };
    let soldier = battle.spawn(soldier).expect("a borg that starts");
    for _ in 0..LANDING_TICKS {
        battle
            .advance(|_| UnitCommand::default())
            .expect("no script fails");
    }
    (battle, [carrier, soldier])
}

/// How far above a borg another one of its kind is once it has fallen on it.
fn height_above_its_kind(library: &ContentLibrary, borg: &str) -> f32 {
    let mut battle = battle_in(library, ledge([0.0; 2]));
    let spawn = spawn(library, &mut battle, &borg.parse().expect("a valid name"));
    let carrier = battle.spawn(spawn.clone()).expect("a borg that starts");
    run(&mut battle, LANDING_TICKS);
    let passenger = UnitSpawn {
        position: position(&battle, carrier) + Vec3::Y * HIGH_FALL,
        ..spawn
    };
    let passenger = battle.spawn(passenger).expect("a borg that starts");
    run(&mut battle, LANDING_TICKS * 2);
    position(&battle, passenger).y - position(&battle, carrier).y
}

fn run(battle: &mut Battle, ticks: u32) {
    for _ in 0..ticks {
        battle
            .advance(|_| UnitCommand::default())
            .expect("no script fails");
    }
}

#[test]
fn nobody_stands_on_a_borg_with_the_size_of_a_man() {
    for library in libraries() {
        let hero = HERO.parse().expect("a valid name");
        assert!(!library.borgs[&hero].carry_volumes.is_empty());
        let (battle, [hero, soldier]) = loaded(library, &hero);
        let soldier = battle.unit(soldier).expect("the soldier").state();
        assert!(!soldier.stands_on_unit());
        let height = soldier.position.y - position(&battle, hero).y;
        assert!(
            height < battle.unit(hero).expect("the hero").profile().borg.body.height,
            "{height}"
        );
    }
}

#[test]
fn a_flat_top_holds_what_falls_on_it() {
    for library in libraries() {
        for (borg, height) in FLAT_TOPS {
            let above = height_above_its_kind(library, borg);
            assert!((above - height).abs() < NEARLY, "{borg}: {above}");
        }
        for borg in OTHER_TOPS {
            assert!(height_above_its_kind(library, borg).abs() < NEARLY, "{borg}");
        }
    }
}

#[test]
fn a_borg_goes_where_what_it_stands_on_goes() {
    for library in libraries() {
        let giant = GIANT.parse().expect("a valid name");
        let (mut battle, [carrier, soldier]) = loaded(library, &giant);
        let offset = position(&battle, soldier) - position(&battle, carrier);
        let start = position(&battle, carrier);
        for _ in 0..WALKING_TICKS {
            let ahead = UnitCommand {
                stick: Vec2::new(0.6, 0.8) * WALK_TILT,
                ..UnitCommand::default()
            };
            let rests = UnitCommand::default();
            battle
                .advance(|unit| if unit == carrier { ahead } else { rests })
                .expect("no script fails");
        }
        let covered = position(&battle, carrier) - start;
        assert!(covered.length() > FALL, "{covered}");
        let place = position(&battle, soldier) - position(&battle, carrier);
        assert!(
            (place.length() - offset.length()).abs() < SWAY,
            "{place} {offset}"
        );
    }
}

#[test]
fn the_dust_of_a_borg_that_lands_lies_on_what_carries_it() {
    for library in libraries() {
        let giant = GIANT.parse().expect("a valid name");
        let (mut battle, [carrier, soldier]) = loaded(library, &giant);
        let viewer = Viewer {
            eye: Vec3::Z,
            height: Vec3::Y,
        };
        let mut heights = Vec::new();
        for tick in 0..JUMPING_TICKS {
            let jumps = UnitCommand {
                jump: tick == 0,
                ..UnitCommand::default()
            };
            let rests = UnitCommand::default();
            battle
                .advance(|unit| if unit == soldier { jumps } else { rests })
                .expect("no script fails");
            let effects = battle.effects().iter();
            let dust = effects.filter(|effect| effect.id.as_str() == "landing_dust");
            let dust = dust.flat_map(|effect| effect.sights(viewer, 1.0));
            heights.extend(dust.map(|sight| sight.placement.translation.y));
        }
        assert!(
            battle
                .unit(soldier)
                .expect("the soldier")
                .state()
                .stands_on_unit()
        );
        let [ground, feet] = [carrier, soldier].map(|unit| position(&battle, unit).y);
        assert!(feet > ground + FALL && !heights.is_empty(), "{ground} {feet}");
        assert!(
            heights.iter().all(|height| (feet - height).abs() < NEARLY),
            "{feet} {heights:?}"
        );
    }
}

#[test]
fn a_gunman_pushed_back_by_its_shot_only_takes_off_from_the_floor() {
    for library in libraries() {
        let giant = GIANT.parse().expect("a valid name");
        let highest_speed = |battle: &mut Battle, gunman: UnitId| {
            let mut speeds = Vec::new();
            for tick in 0..JUMPING_TICKS {
                let shoots = UnitCommand {
                    special: tick == 0,
                    ..UnitCommand::default()
                };
                let rests = UnitCommand::default();
                battle
                    .advance(|unit| if unit == gunman { shoots } else { rests })
                    .expect("no script fails");
                let state = battle.unit(gunman).expect("the gunman").state();
                speeds.push(Vec2::new(state.speed, state.vertical_speed));
            }
            speeds.into_iter().fold(Vec2::ZERO, Vec2::max)
        };
        let (mut battle, [_, gunman]) = loaded_with(library, &giant, GUNMAN);
        let state = battle.unit(gunman).expect("the gunman").state();
        assert!(state.stands_on_unit());
        let carried = highest_speed(&mut battle, gunman);

        let mut battle = battle_in(library, ledge([0.0; 2]));
        let gunman = spawn(library, &mut battle, &GUNMAN.parse().expect("a valid name"));
        let gunman = battle.spawn(gunman).expect("a borg that starts");
        for _ in 0..LANDING_TICKS {
            battle
                .advance(|_| UnitCommand::default())
                .expect("no script fails");
        }
        let on_floor = highest_speed(&mut battle, gunman);
        assert_eq!(carried.x, on_floor.x);
        assert!(carried.x > 0.0 && on_floor.y > 0.0, "{carried} {on_floor}");
        assert_eq!(carried.y, 0.0);
    }
}

/// A ceiling that is as high as told in the middle of the stage, and lower the farther from it.
fn roof(top: f32) -> CollisionMesh {
    let corner = |[x, z]: [f32; 2]| Vec3::new(x * SIZE, top - ROOF_DROP * SIZE, z * SIZE);
    let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(corner);
    let slopes = (0..corners.len()).map(|side| {
        let corners = [Vec3::Y * top, corners[side], corners[(side + 1) % corners.len()]];
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        CollisionTriangle {
            corners,
            normal: (normal * -normal.y.signum()).normalize(),
        }
    });
    CollisionMesh::new(slopes.collect())
}

#[test]
fn a_ceiling_makes_a_borg_and_what_carries_it_under_it_smaller() {
    for library in libraries() {
        let giant = GIANT.parse().expect("a valid name");
        let (battle, units) = loaded(library, &giant);
        let feet = position(&battle, units[1]).y;
        let soldier = battle.unit(units[1]).expect("the soldier").profile();
        let height = soldier.borg.body.height;
        let floor = level(0.0, [-SIZE, SIZE]);
        let arena = Arena::new(ArenaSurfaces {
            ceiling: roof(feet + height * ROOM),
            ..surfaces(CollisionMesh::new(floor.into()))
        });
        let (mut battle, units) = loaded_in(library, arena, &giant, SOLDIER);
        let sizes = |battle: &Battle| {
            let states = units.map(|unit| battle.unit(unit).expect("a unit").state());
            let sizes = states.map(|state| state.size);
            states[1].stands_on_unit().then_some(sizes)
        };
        assert_eq!(sizes(&battle), Some([1.0; 2]));
        let mut smallest = [1.0_f32; 2];
        for _ in 0..WALKING_TICKS {
            let ahead = UnitCommand {
                stick: Vec2::Y * WALK_TILT,
                ..UnitCommand::default()
            };
            let rests = UnitCommand::default();
            battle
                .advance(|unit| if unit == units[0] { ahead } else { rests })
                .expect("no script fails");
            if let Some(sizes) = sizes(&battle) {
                smallest = [0, 1].map(|unit| smallest[unit].min(sizes[unit]));
            }
        }
        assert!(
            smallest.iter().all(|&size| size > 0.5 && size < 1.0),
            "{smallest:?}"
        );
    }
}
