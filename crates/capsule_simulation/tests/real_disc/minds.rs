//! The units the machine plays go round obstacles, climb, attack, and obey their orders.

use std::collections::BTreeMap;

use capsule_content::definition::StageBounds;
use capsule_content::definition::borg::BorgDefinition;
use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_model::collision::{CollisionMesh, CollisionTriangle};
use capsule_simulation::arena::{Arena, ArenaMargins, ArenaSurfaces};
use capsule_simulation::battle::{Battle, BattleEvent, UnitOrders};
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitId;
use glam::{Vec2, Vec3};

use crate::support::{Spawner, WALK_TILT, battle, battle_in, libraries, libraries_with, mission};

/// Borg whose attacks are the ones of the original.
const NINJA: &str = "pl0000";
/// Borg that loses quickly.
const FRAIL: &str = "pl0105";
/// Borg whose shot can gather.
const SHOT_THAT_GATHERS: &str = "pl0205";
/// Borgs that never land: a plane, which the stick turns, and one that goes where the stick leads.
const FLYERS: [&str; 2] = ["pl0d00", "pl0d02"];
/// Beginning of the names of the roles that shoot.
const SHOT_ROLES: &str = "shot";
/// Beginnings of the names of the roles that attack.
const ATTACK_ROLES: [&str; 3] = ["near", SHOT_ROLES, "special"];
/// The best way of playing.
const BEST_SKILL: u32 = 15;
/// Half of the side of the stages made here.
const HALF_SIDE: f32 = 2000.0;
const TOP: f32 = 3000.0;
/// Distance between the middle of the stage and each unit.
const HALF_GAP: f32 = 600.0;

fn id(name: &str) -> DefinitionId {
    name.parse().expect("a valid name")
}

/// A flat piece with four sides, seen from the side `normal` leads to.
fn piece(corners: [Vec3; 4], normal: Vec3) -> [CollisionTriangle; 2] {
    let [first, second, third, fourth] = corners;
    [[first, second, third], [first, third, fourth]].map(|corners| CollisionTriangle { corners, normal })
}

/// A level piece of floor.
fn ground(minimum: Vec2, maximum: Vec2, height: f32) -> [CollisionTriangle; 2] {
    let corners = [
        Vec3::new(minimum.x, height, minimum.y),
        Vec3::new(maximum.x, height, minimum.y),
        Vec3::new(maximum.x, height, maximum.y),
        Vec3::new(minimum.x, height, maximum.y),
    ];
    piece(corners, Vec3::Y)
}

/// The four sides of a block that stands on the ground.
fn sides(minimum: Vec2, maximum: Vec2, height: f32) -> Vec<CollisionTriangle> {
    let corners = [
        minimum,
        Vec2::new(maximum.x, minimum.y),
        maximum,
        Vec2::new(minimum.x, maximum.y),
    ];
    let normals = [Vec3::NEG_Z, Vec3::X, Vec3::Z, Vec3::NEG_X];
    (0..corners.len())
        .flat_map(|side| {
            let (start, end) = (corners[side], corners[(side + 1) % corners.len()]);
            let at = |corner: Vec2, height: f32| Vec3::new(corner.x, height, corner.y);
            let corners = [at(start, 0.0), at(end, 0.0), at(end, height), at(start, height)];
            piece(corners, normals[side])
        })
        .collect()
}

/// A flat stage with a block on it.
fn stage_with_a_block(minimum: Vec2, maximum: Vec2, height: f32) -> Arena {
    let half = Vec2::splat(HALF_SIDE);
    let floor = ground(-half, half, 0.0)
        .into_iter()
        .chain(ground(minimum, maximum, height));
    Arena::new(ArenaSurfaces {
        floor: CollisionMesh::new(floor.collect()),
        walls: CollisionMesh::new(sides(minimum, maximum, height)),
        ceiling: CollisionMesh::default(),
        bounds: StageBounds {
            minimum: [-HALF_SIDE, -100.0, -HALF_SIDE],
            maximum: [HALF_SIDE, TOP, HALF_SIDE],
        },
        margins: ArenaMargins {
            units: 0.0,
            shots: 0.0,
            lowest_shot: -100.0,
            hanging_wall: -0.5,
        },
    })
}

/// A ninja that does nothing, and a hunter the machine plays, on both sides of the middle of a stage.
struct Hunt {
    battle: Battle,
    target: UnitId,
    hunter: UnitId,
}

impl Hunt {
    fn new(library: &ContentLibrary, arena: Arena, hunter: &str, orders: UnitOrders) -> Self {
        let mut battle = battle_in(library, arena);
        let mut spawner = Spawner::new(library);
        let mut unit = |borg: &str, x: f32, team: usize| {
            let mut unit = spawner.spawn(&mut battle, &id(borg));
            unit.team = team;
            let floor = battle.arena().floor_at(x, 0.0, f32::MAX);
            unit.position = Vec3::new(x, floor.height, 0.0);
            unit
        };
        let target = unit(NINJA, -HALF_GAP, 0);
        let mut hunter = unit(hunter, HALF_GAP, 1);
        let (mind, _) = library.minds.first_key_value().expect("a mind");
        hunter.mind = Some(mind.clone());
        hunter.orders = orders;
        let target = battle.spawn(target).expect("a borg that starts");
        let hunter = battle.spawn(hunter).expect("a borg that starts");
        Self {
            battle,
            target,
            hunter,
        }
    }

    /// Hits the hunter gives in so many ticks.
    fn hits(&mut self, ticks: u32) -> usize {
        let mut count = 0;
        for _ in 0..ticks {
            self.battle
                .advance(|_| UnitCommand::default())
                .expect("no script fails");
            let hits = self.battle.hits().iter();
            count += hits
                .filter(|hit| hit.attacker == self.hunter && hit.victim == Some(self.target))
                .count();
        }
        count
    }

    /// Whether something the hunter has thrown holds a unit, which pulls both of them.
    fn is_pulled(&self) -> bool {
        let mut things = self.battle.projectiles().iter();
        things.any(|thing| thing.owner == self.hunter && thing.held_unit().is_some())
    }

    /// Whether the body of the hunter, or its upper body, has a role with one of these beginnings.
    fn plays(&self, roles: &[&str]) -> bool {
        let hunter = self.battle.unit(self.hunter).expect("the unit stays").state();
        let layers = std::iter::once(&hunter.body).chain(&hunter.upper);
        layers
            .into_iter()
            .any(|layer| roles.iter().any(|role| layer.role.starts_with(role)))
    }
}

fn best() -> UnitOrders {
    UnitOrders {
        skill: BEST_SKILL,
        ..UnitOrders::default()
    }
}

#[test]
fn a_unit_goes_round_an_obstacle_to_its_target() {
    const TICKS: u32 = 3600;
    for library in libraries() {
        // The block goes up to the top of the stage: nothing passes over it.
        let arena = stage_with_a_block(Vec2::new(-50.0, -400.0), Vec2::new(50.0, 400.0), TOP);
        let mut hunt = Hunt::new(library, arena, NINJA, best());
        assert!(hunt.hits(TICKS) > 0);
    }
}

#[test]
fn a_unit_climbs_to_a_target_above_it() {
    const TICKS: u32 = 3600;
    for library in libraries() {
        let arena = stage_with_a_block(Vec2::new(-1000.0, -400.0), Vec2::new(-200.0, 400.0), 300.0);
        let mut hunt = Hunt::new(library, arena, NINJA, best());
        assert!(hunt.hits(TICKS) > 0);
    }
}

#[test]
fn a_better_unit_attacks_more_often() {
    const TICKS: u32 = 3600;
    for library in libraries() {
        let hits = |skill| {
            let arena = stage_with_a_block(Vec2::splat(1500.0), Vec2::splat(1600.0), 100.0);
            let orders = UnitOrders { skill, ..best() };
            Hunt::new(library, arena, NINJA, orders).hits(TICKS)
        };
        let (worst, best) = (hits(0), hits(BEST_SKILL));
        assert!(worst < best, "{worst} hits, then {best}");
    }
}

#[test]
fn a_unit_holds_the_button_of_a_strong_attack_until_it_is_ready() {
    const TICKS: u32 = 7200;
    for library in libraries() {
        let arena = stage_with_a_block(Vec2::splat(1500.0), Vec2::splat(1600.0), 100.0);
        let mut hunt = Hunt::new(library, arena, SHOT_THAT_GATHERS, best());
        let has_shot = (0..TICKS).any(|_| {
            hunt.hits(1);
            let hunter = hunt.battle.unit(hunt.hunter).expect("the unit stays");
            hunter.state().body.role.starts_with("shot_charged")
        });
        assert!(has_shot);
    }
}

#[test]
fn the_machine_plays_the_borgs_that_move_or_attack_in_their_own_way() {
    const TICKS: u32 = 1200;
    /// A slow borg that attacks for longer than this has little time left to walk.
    const LONG_ATTACKS: usize = 400;
    /// Part of the way it could run in that time that a borg leaves its place by, when it is too slow to go far.
    const SHARE_OF_THE_WAY: f32 = 0.125;
    for library in libraries() {
        let (_, mind) = library.minds.first_key_value().expect("a mind");
        let habits = mind.values["habits"].as_table().expect("borgs with habits");
        // Every borg with a habit, and one of each way to move, but those that only go where another one takes them.
        let is_carried = |borg: &BorgDefinition| {
            borg.actions
                .get("idle")
                .is_some_and(|action| action.as_str() == "ride")
        };
        let forms: BTreeMap<_, _> = library
            .borgs
            .iter()
            .filter(|(_, borg)| !is_carried(borg))
            .map(|(id, borg)| (borg.tactics.form, id))
            .collect();
        let with_habits = library.borgs.keys().filter(|id| habits.contains_key(id.as_str()));
        let mut idle = BTreeMap::new();
        for borg in forms.into_values().chain(with_habits) {
            let arena = stage_with_a_block(Vec2::splat(1500.0), Vec2::splat(1600.0), 100.0);
            let mut hunt = Hunt::new(library, arena, borg.as_str(), best());
            let place = |hunt: &Hunt| {
                hunt.battle
                    .unit(hunt.hunter)
                    .expect("the unit stays")
                    .state()
                    .position
            };
            let start = place(&hunt);
            let speed = library.borgs[borg].movement.run.speed;
            let least = (HALF_GAP / 2.0).min(speed * TICKS as f32 * SHARE_OF_THE_WAY);
            let mut attack_ticks = 0;
            let moves = (0..TICKS).any(|_| {
                hunt.hits(1);
                attack_ticks += usize::from(hunt.plays(&ATTACK_ROLES));
                place(&hunt).with_y(0.0).distance(start.with_y(0.0)) > least
            });
            hunt.hits(TICKS);
            if speed > 0.0 && !moves && attack_ticks <= LONG_ATTACKS {
                idle.insert(borg, attack_ticks);
            }
        }
        assert!(
            idle.is_empty(),
            "these stay in place, for all the ticks of their attacks: {idle:?}"
        );
    }
}

#[test]
fn the_machine_makes_the_worms_that_have_this_habit_let_out_their_line() {
    const TICKS: u32 = 3600;
    for library in libraries() {
        for worm in ["pl0501", "pl050d"] {
            let arena = stage_with_a_block(Vec2::splat(1500.0), Vec2::splat(1600.0), 100.0);
            let mut hunt = Hunt::new(library, arena, worm, best());
            let has_left = (0..TICKS).any(|_| {
                hunt.hits(1);
                let hunter = hunt.battle.unit(hunt.hunter).expect("the unit stays").state();
                hunter.held.contains("special") || hunter.ammunition["special"].reload_ticks > 0.0
            });
            let id: DefinitionId = worm.parse().expect("a valid name");
            assert!(has_left, "{worm}");
            assert!(
                !library.borgs[&id].tactics.attacks.contains_key("special"),
                "{worm}"
            );
        }
    }
}

#[test]
fn a_unit_that_never_lands_keeps_its_height_and_shoots() {
    /// Long enough for the one that goes where the stick leads to shoot several times: it seldom faces its target.
    const TICKS: u32 = 10_800;
    /// Time it has to reach its height, at the start and once its own hook has pulled it down.
    const RISE_TICKS: u32 = 600;
    const LOWEST: f32 = 300.0;
    const HIGHEST: f32 = 2000.0;
    for library in libraries() {
        for borg in FLYERS {
            let arena = stage_with_a_block(Vec2::splat(1500.0), Vec2::splat(1600.0), 100.0);
            let mut hunt = Hunt::new(library, arena, borg, best());
            let mut has_shot = false;
            let mut rises_since = 0;
            for tick in 0..TICKS {
                hunt.hits(1);
                if hunt.is_pulled() {
                    rises_since = tick;
                }
                let hunter = hunt.battle.unit(hunt.hunter).expect("the unit stays").state();
                let height = hunter.position.y;
                assert!(
                    (LOWEST..HIGHEST).contains(&height) || tick - rises_since < RISE_TICKS,
                    "{borg} at {height} on tick {tick}"
                );
                has_shot |= hunt.plays(&[SHOT_ROLES]);
            }
            assert!(has_shot, "{borg} never shoots");
        }
    }
}

/// Leaves the place of the start, then does nothing.
fn walk_down(battle: &Battle) -> UnitCommand {
    /// Height of the tower the player starts on.
    const TOWER: f32 = 1500.0;
    let mut units = battle.units();
    let is_high = units
        .next()
        .is_some_and(|(_, unit)| unit.state().position.y > TOWER);
    UnitCommand {
        stick: if is_high { Vec2::Y * WALK_TILT } else { Vec2::ZERO },
        ..UnitCommand::default()
    }
}

#[test]
fn the_enemy_of_a_mission_defeats_a_player_who_does_nothing() {
    const TICKS: u32 = 20_000;
    const LOSSES: usize = 3;
    for library in libraries() {
        let play = || {
            let mut battle = mission(library, "mission_002", &[FRAIL; 4], 1);
            let mut losses = Vec::new();
            for tick in 0..TICKS {
                let command = walk_down(&battle);
                battle.advance(|_| command).expect("no script fails");
                let defeats = battle.events().iter();
                let count = defeats.filter(|event| matches!(event, BattleEvent::Defeated { .. }));
                losses.extend(count.map(|_| tick));
                if battle.outcome().is_some() {
                    break;
                }
            }
            let positions: Vec<Vec3> = battle.units().map(|(_, unit)| unit.state().position).collect();
            (losses, positions)
        };
        let (losses, positions) = play();
        assert!(losses.len() >= LOSSES, "{losses:?}");
        assert_eq!((losses, positions), play());
    }
}

#[test]
fn the_enemies_of_the_practice_do_not_attack() {
    const TICKS: u32 = 3600;
    for library in libraries() {
        let mut battle = mission(library, "mission_001", &[NINJA; 2], 1);
        for _ in 0..TICKS {
            battle
                .advance(|_| UnitCommand::default())
                .expect("no script fails");
            assert!(battle.hits().is_empty());
        }
    }
}

#[test]
fn the_other_enemies_find_a_player_who_does_nothing() {
    /// A mission on the stage of the practice, and one that two players can have together.
    const MISSIONS: [&str; 2] = ["mission_016", "mission_146"];
    const TICKS: u32 = 3600;
    for library in libraries() {
        for name in MISSIONS {
            let mut battle = mission(library, name, &[NINJA; 2], 1);
            let is_hit = (0..TICKS).any(|_| {
                let result = battle.advance(|_| UnitCommand::default());
                result.expect("no script fails");
                !battle.hits().is_empty()
            });
            assert!(is_hit, "nobody attacks in {name}");
        }
    }
}

/// Fills the burst of a team with its hits, and tells whether the burst starts.
///
/// The first unit strikes a victim, `calls` telling when a player who leads it asks for the burst.
fn bursts(library: &ContentLibrary, is_led_by_a_player: bool, calls: bool) -> bool {
    const TICKS: u32 = 3600;
    let mut battle = battle(library);
    let mut spawner = Spawner::new(library);
    let (mind, _) = library.minds.first_key_value().expect("a mind");
    let mut place = |x: f32, z: f32, team: usize, mind: Option<&DefinitionId>| {
        let mut unit = spawner.spawn(&mut battle, &id(NINJA));
        unit.team = team;
        unit.position += Vec3::new(x, 0.0, z);
        unit.mind = mind.cloned();
        unit.orders = best();
        battle.spawn(unit).expect("a borg that starts")
    };
    let striker = place(0.0, 0.0, 0, (!is_led_by_a_player).then_some(mind));
    place(100.0, 0.0, 0, Some(mind));
    place(0.0, 200.0, 1, None);
    (0..TICKS).any(|tick| {
        let is_ready = battle.teams()[&0].burst.is_ready();
        let command = |unit| UnitCommand {
            attack: unit == striker && !is_ready && tick % 20 == 0,
            burst: unit == striker && is_ready && calls && tick % 2 == 0,
            ..UnitCommand::default()
        };
        battle.advance(command).expect("no script fails");
        battle.events().contains(&BattleEvent::Burst { team: 0 })
    })
}

#[test]
fn a_unit_answers_a_partner_who_asks_for_the_burst() {
    for mut library in libraries_with("none") {
        for rules in library.rules.values_mut() {
            rules.burst.full = 10.0;
        }
        assert!(bursts(&library, true, true));
        assert!(!bursts(&library, true, false), "it waits for the player");
        assert!(bursts(&library, false, false), "it waits for nobody");
    }
}
