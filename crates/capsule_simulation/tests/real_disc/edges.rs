//! What happens to the units that are hit against the edges of the stage or of a floor.

use std::ops::Range;

use capsule_content::definition::StageBounds;
use capsule_content::library::ContentLibrary;
use capsule_model::collision::{CollisionMesh, CollisionTriangle};
use capsule_simulation::angle::Heading;
use capsule_simulation::arena::{Arena, ArenaMargins, ArenaSurfaces};
use capsule_simulation::battle::Battle;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitState;
use glam::{Vec2, Vec3};

use crate::duel::{Duel, attack_every};
use crate::support::{Spawner, battle, battle_in, libraries};

const NINJA: &str = "pl0000";
/// Distance between two borgs, one of which strikes the other.
const CLOSE: f32 = 150.0;
const ATTACK_PERIOD: u32 = 20;
const LONGEST_FIGHT: u32 = 1200;
const LONGEST_FALL: u32 = 120;
/// Ticks after which a thrown borg can put itself back on its feet, whatever holds it.
const RECOVERY_TICKS: i64 = 30;
/// Ticks between two presses of the button that puts it back.
const JUMP_PERIOD: u32 = 2;
/// Ticks after which a borg that has gone over a ledge can steer.
const STEER_TICKS: usize = 30;
/// Half the size of a floor cut in two in its middle.
pub const SIZE: f32 = 2000.0;
const DROP: f32 = 400.0;
/// Depth of a floor that a borg takes a long time to reach.
const ABYSS: f32 = 8000.0;
/// Depth of a floor that a borg does not reach before the end of a throw.
const CHASM: f32 = 12_000.0;
/// Depth of a funnel.
const FUNNEL: f32 = 1000.0;
/// Half the width of its top: its walls are steep enough for a throw to go from one to the other.
const FUNNEL_MOUTH: f32 = 150.0;
/// Distance of a borg to the edge of the floor.
const BRINK: f32 = 25.0;
/// Distances to the edge from which some throw goes over it.
const BRINKS: [f32; 4] = [BRINK, 100.0, 200.0, 300.0];
/// Slots a skeleton can have.
const SLOTS: usize = 64;
/// How well a body follows its movement, 1 being exactly.
const ALONG: f32 = 0.9;
/// Ticks at which the borg that is struck jumps, the blow finding it in the air after some of them.
const JUMPS: Range<u32> = 0..40;
/// Ticks after which a borg that a blow makes fall finds its balance by itself.
const THROW_TICKS: i64 = 300;
/// Most ticks a blow stops a borg for, which do not count.
const STOPPED_TICKS: i64 = 20;
/// A height that a borg which only slides on the floor never reaches.
const THROW_HEIGHT: f32 = 100.0;

/// A level part of a floor, from one end to the other.
pub fn level(height: f32, [near, far]: [f32; 2]) -> [CollisionTriangle; 2] {
    let corner = |x: f32, z: f32| Vec3::new(x, height, z);
    let corners = [
        corner(-SIZE, near),
        corner(-SIZE, far),
        corner(SIZE, far),
        corner(SIZE, near),
    ];
    [[0, 1, 2], [0, 2, 3]].map(|indices| CollisionTriangle {
        corners: indices.map(|index| corners[index]),
        normal: Vec3::Y,
    })
}

/// A stage whose floor has a height on each side of its middle.
pub fn ledge([near, far]: [f32; 2]) -> Arena {
    let floor = [level(near, [-SIZE, 0.0]), level(far, [0.0, SIZE])];
    Arena::new(surfaces(CollisionMesh::new(
        floor.into_iter().flatten().collect(),
    )))
}

/// A stage that only has a floor.
pub fn surfaces(floor: CollisionMesh) -> ArenaSurfaces {
    ArenaSurfaces {
        floor,
        walls: CollisionMesh::default(),
        ceiling: CollisionMesh::default(),
        bounds: StageBounds {
            minimum: [-SIZE, -CHASM, -SIZE],
            maximum: [SIZE, SIZE, SIZE],
        },
        margins: ArenaMargins {
            units: 0.0,
            shots: 0.0,
            lowest_shot: -CHASM,
            hanging_wall: -0.5,
        },
    }
}

/// A pit whose four walls come closer to one another until nothing can go between them, far above the floor.
fn funnel() -> Arena {
    let corner = |turn: usize, half: f32, height: f32| {
        let [x, z] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]][turn % 4];
        Vec3::new(x * half, height, z * half)
    };
    let sides = (0..4).flat_map(|turn| {
        let [first, second] = [turn, turn + 1].map(|turn| corner(turn, FUNNEL_MOUTH, 0.0));
        let [third, last] = [turn + 1, turn].map(|turn| corner(turn, 0.0, -FUNNEL));
        let normal = (second - first).cross(last - first).normalize();
        let normal = if normal.y < 0.0 { -normal } else { normal };
        [[first, second, third], [first, third, last]].map(|corners| CollisionTriangle { corners, normal })
    });
    Arena::new(ArenaSurfaces {
        walls: CollisionMesh::new(sides.collect()),
        ..surfaces(CollisionMesh::new(level(-ABYSS, [-SIZE, SIZE]).into()))
    })
}

/// A ninja that strikes another one.
struct Meeting {
    /// Where the one that is struck stands.
    place: Vec3,
    /// Hit points of the one that is struck, if they are not the usual ones.
    health: Option<u32>,
}

impl Meeting {
    /// Two ninjas like any others.
    const fn at(place: Vec3) -> Self {
        Self { place, health: None }
    }

    fn duel(self, library: &ContentLibrary, mut battle: Battle) -> Duel {
        let ninja = NINJA.parse().expect("a valid name");
        let mut spawner = Spawner::new(library);
        let mut fighter = spawner.spawn(&mut battle, &ninja);
        let mut borg = library.borgs[&ninja].clone();
        let health = self.health.into_iter().cycle();
        for (usual, health) in borg.health.values_mut().flatten().zip(health) {
            *usual = health;
        }
        let mut victim = spawner.spawn_borg(&battle, &ninja, borg);
        fighter.position = self.place - Vec3::Z * CLOSE;
        victim.position = fighter.position;
        Duel::against(battle, fighter, victim, CLOSE)
    }
}

/// Whether the victim comes to some state while it is struck.
fn comes_to(duel: &mut Duel, mut is_reached: impl FnMut(&UnitState) -> bool) -> bool {
    (0..LONGEST_FIGHT).any(|tick| {
        duel.run(1, |_| attack_every(ATTACK_PERIOD)(tick));
        is_reached(duel.state(duel.victim))
    })
}

/// How many ticks the victim takes to put itself back on its feet once nothing holds it, and 0 when something still does,
/// if it presses the jump button from time to time.
fn recovery_delay(duel: &mut Duel) -> Option<u32> {
    let victim = duel.victim;
    let mut free_ticks = 0;
    (0..LONGEST_FALL).find_map(|tick| {
        let command = |unit| UnitCommand {
            jump: unit == victim && tick % JUMP_PERIOD == 0,
            ..UnitCommand::default()
        };
        let state = duel.state(victim);
        let is_free = state.reaction_ticks + 1 >= RECOVERY_TICKS && state.freeze_ticks <= 1;
        free_ticks += u32::from(is_free);
        duel.battle.advance(command).expect("no script fails");
        (duel.state(victim).body.role == "recover_start").then_some(if is_free { free_ticks } else { 0 })
    })
}

#[test]
fn a_thrown_borg_is_back_on_its_feet_with_the_jump_button() {
    for library in libraries() {
        let delay = BRINKS.into_iter().find_map(|brink| {
            let battle = battle_in(library, ledge([0.0, -ABYSS]));
            let mut duel = Meeting::at(-Vec3::Z * brink).duel(library, battle);
            let is_thrown = |unit: &UnitState| unit.body.role == "knockdown";
            comes_to(&mut duel, is_thrown).then(|| recovery_delay(&mut duel))?
        });
        let delay = delay.expect("a fall that lasts");
        assert!((1..=JUMP_PERIOD).contains(&delay), "{delay}");
    }
}

/// How much the body of a borg that is beaten in its fall goes along its movement in the end.
fn last_throw(library: &ContentLibrary, jump: u32) -> Option<f32> {
    let meeting = Meeting {
        health: Some(1),
        ..Meeting::at(Vec3::ZERO)
    };
    let mut duel = meeting.duel(library, battle_in(library, ledge([0.0; 2])));
    let victim = duel.victim;
    let place = |duel: &Duel, slot: usize| -> Option<Vec3> {
        let pose = &duel.battle.unit(victim)?.pose().pose;
        pose.in_slot(slot).map(|joint| joint.translation.into())
    };
    let heights = (0..SLOTS).filter_map(|slot| Some((slot, place(&duel, slot)?.y)));
    let heights: Vec<(usize, f32)> = heights.collect();
    let (feet, _) = *heights.iter().min_by(|one, other| one.1.total_cmp(&other.1))?;
    let (head, _) = *heights.iter().max_by(|one, other| one.1.total_cmp(&other.1))?;
    let mut along = None;
    for tick in 0..LONGEST_FIGHT {
        let strikes = attack_every(ATTACK_PERIOD)(tick);
        let jumps = UnitCommand {
            jump: tick == jump,
            ..UnitCommand::default()
        };
        duel.battle
            .advance(|unit| if unit == victim { jumps } else { strikes })
            .expect("no script fails");
        let Some(unit) = duel.battle.unit(victim) else {
            break;
        };
        let state = unit.state();
        if state.body.role == "knockdown" && state.is_defeated && state.body.sequence.aims {
            let body = place(&duel, head)? - place(&duel, feet)?;
            let movement = state.heading.vector() * state.speed + Vec3::Y * state.vertical_speed;
            along = Some(body.normalize().dot(movement.normalize()).abs());
        }
    }
    along
}

#[test]
fn a_beaten_borg_flies_along_its_movement() {
    for library in libraries() {
        // Any blow throws a borg that is in the air.
        let along = JUMPS.into_iter().find_map(|jump| last_throw(library, jump));
        let along = along.expect("a throw that beats it");
        assert!(along > ALONG, "{along}");
    }
}

#[test]
fn the_edge_of_the_stage_sends_back_a_thrown_borg() {
    for library in libraries() {
        let battle = battle(library);
        let arena = battle.arena();
        let edge = arena.inside(Vec3::Z * f32::MAX);
        let edge = edge.with_y(arena.floor_at(edge.x, edge.z, f32::MAX).height);
        let mut duel = Meeting::at(edge).duel(library, battle);
        let is_sent_back = |unit: &UnitState| {
            unit.body.role == "knockdown" && unit.freeze_ticks > 0 && unit.heading.vector().z < 0.0
        };
        assert!(comes_to(&mut duel, is_sent_back), "{:?}", duel.victim_actions);
        let shown = duel.battle.effects().iter().map(|effect| effect.id.as_str());
        let shown: Vec<_> = shown.collect();
        assert!(
            ["edge_hit", "edge_side"].iter().all(|name| shown.contains(name)),
            "{shown:?}"
        );
    }
}

#[test]
fn a_borg_struck_off_a_ledge_falls_to_the_ground_below() {
    for library in libraries() {
        let battle = battle_in(library, ledge([0.0, -DROP]));
        let mut duel = Meeting::at(-Vec3::Z * BRINK).duel(library, battle);
        assert!(
            comes_to(&mut duel, |unit| unit.body.role == "slip"),
            "{:?}",
            duel.victim_actions
        );
        duel.run(LONGEST_FIGHT / 10, |_| UnitCommand::default());
        assert!(
            duel.victim_actions.contains("downed"),
            "{:?}",
            duel.victim_actions
        );
        assert!(duel.state(duel.victim).position.y < -DROP / 2.0);
    }
}

#[test]
fn a_cannon_that_pushes_itself_off_a_ledge_only_falls_once_its_attack_is_over() {
    const CANNON: &str = "pl0c04";
    const TARGET_DISTANCE: f32 = 1500.0;
    const CHARGE_TICKS: u32 = 650;
    for library in libraries() {
        let mut battle = battle_in(library, ledge([-DROP, 0.0]));
        let mut spawner = Spawner::new(library);
        let mut fighter = spawner.spawn(&mut battle, &CANNON.parse().expect("a valid name"));
        let mut victim = spawner.spawn(&mut battle, &NINJA.parse().expect("a valid name"));
        fighter.position = Vec3::Z * BRINK;
        victim.position = fighter.position;
        let mut duel = Duel::against(battle, fighter, victim, TARGET_DISTANCE);
        let mut states = Vec::new();
        for tick in 0..CHARGE_TICKS + LONGEST_FIGHT {
            duel.run(1, |_| UnitCommand {
                special: tick < CHARGE_TICKS,
                ..UnitCommand::default()
            });
            states.push(duel.state(duel.fighter).clone());
        }
        let last = states.iter().rfind(|state| state.body.role == "special_charged");
        let last = last.expect("a shot of its great cannon");
        assert!(!last.grounded && last.position.z < 0.0, "{:?}", last.position);
        assert!(last.position.y.abs() < 1.0, "{:?}", last.position);
        assert!(states.iter().any(|state| state.body.role == "fall"));
        assert!(duel.state(duel.fighter).position.y < -DROP / 2.0);
    }
}

#[test]
fn a_blow_on_the_ground_throws_a_borg_into_the_air() {
    for library in libraries() {
        let battle = battle_in(library, ledge([0.0; 2]));
        let mut duel = Meeting::at(Vec3::ZERO).duel(library, battle);
        assert!(comes_to(&mut duel, |unit| unit.body.role == "knockdown"));
        let mut top = 0.0_f32;
        for _ in 0..LONGEST_FALL {
            duel.run(1, |_| UnitCommand::default());
            top = top.max(duel.state(duel.victim).position.y);
        }
        assert!(top > THROW_HEIGHT, "{top}");
        assert!(
            duel.victim_actions.contains("downed"),
            "{:?}",
            duel.victim_actions
        );
    }
}

#[test]
fn a_borg_thrown_between_walls_goes_up() {
    for library in libraries() {
        let mut duel = Meeting::at(Vec3::ZERO).duel(library, battle_in(library, funnel()));
        let is_wedged = |unit: &UnitState| unit.is_wedged && unit.body.role == "knockdown";
        assert!(comes_to(&mut duel, is_wedged), "{:?}", duel.victim_actions);
        let height = duel.state(duel.victim).position.y;
        let mut top = height;
        for _ in 0..LONGEST_FALL {
            duel.run(1, |_| UnitCommand::default());
            top = top.max(duel.state(duel.victim).position.y);
        }
        assert!(top > height + THROW_HEIGHT, "{top} {height}");
    }
}

#[test]
fn a_borg_that_falls_for_too_long_after_a_blow_finds_its_balance() {
    for library in libraries() {
        let battle = battle_in(library, ledge([0.0, -CHASM]));
        let mut duel = Meeting::at(-Vec3::Z * BRINK).duel(library, battle);
        let is_falling = |unit: &UnitState| ["slip", "knockdown"].contains(&unit.body.role.as_str());
        let is_over_the_abyss =
            |unit: &UnitState| is_falling(unit) && !unit.grounded && unit.position.z > 0.0;
        assert!(
            comes_to(&mut duel, is_over_the_abyss),
            "{:?}",
            duel.victim_actions
        );
        let mut ticks = 0;
        while is_falling(duel.state(duel.victim)) {
            ticks = duel.state(duel.victim).reaction_ticks;
            duel.run(1, |_| UnitCommand::default());
        }
        let unit = duel.state(duel.victim);
        assert_eq!(unit.body.role, "fall", "after {ticks} ticks");
        assert!(
            (THROW_TICKS..THROW_TICKS + STOPPED_TICKS).contains(&ticks),
            "{ticks}"
        );
        assert!(unit.safe_ticks > 0);
    }
}

/// How far to its side a borg that walks off a ledge has gone, after each tick of its fall.
fn steered_fall(library: &ContentLibrary) -> Vec<f32> {
    let battle = battle_in(library, ledge([0.0, -ABYSS]));
    let mut duel = Meeting::at(-Vec3::Z * BRINK).duel(library, battle);
    let walker = duel.fighter;
    let walks = UnitCommand {
        stick: Vec2::Y,
        view: Heading::of(Vec2::Y),
        ..UnitCommand::default()
    };
    let is_over = (0..LONGEST_FIGHT).any(|_| {
        duel.run(1, |_| walks);
        duel.state(walker).body.role == "fall"
    });
    assert!(is_over, "{}", duel.state(walker).body.role);
    let start = duel.state(walker).position.x;
    let steers = UnitCommand {
        stick: Vec2::X,
        ..walks
    };
    let falls = (0..RECOVERY_TICKS * 2).map(|_| {
        duel.run(1, |_| steers);
        (duel.state(walker).position.x - start).abs()
    });
    falls.collect()
}

#[test]
fn a_borg_that_walks_off_a_ledge_cannot_steer_at_once() {
    for library in libraries() {
        let sides = steered_fall(library);
        let first = sides.iter().position(|side| *side > 1.0);
        let first = first.expect("a fall that ends up steered");
        assert!((STEER_TICKS - 2..=STEER_TICKS + 1).contains(&first), "{first}");
    }
}
