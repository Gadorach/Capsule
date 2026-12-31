//! The stages keep the bodies out of their walls and of their ceilings, and over their floors.

use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_simulation::angle::Heading;
use capsule_simulation::arena::{Arena, Crossing, Surface};
use capsule_simulation::battle::{Battle, UnitSpawn};
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::{UnitId, UnitState};
use glam::{Vec2, Vec3, Vec3Swizzles};

use crate::support::{WALK_TILT, battle_in, libraries, spawn};

/// Distance between two places of a stage where a case is looked for.
const STEP: f32 = 60.0;
/// Directions a wall is looked for in.
const DIRECTIONS: usize = 8;
/// How far a wall that a borg walks to is, at least and at most.
const WAY_TO_WALL: [f32; 2] = [90.0, 250.0];
/// How far a borg that walks along a wall can go.
const FREE_WAY: f32 = 500.0;
/// How far from a wall the way of a borg that walks along it is looked at.
const ROOM: f32 = 50.0;
/// How far a borg that walks into a wall and then along it goes, had there been no wall.
const WALK: f32 = 500.0;
/// Parts of a straight way where the floor is looked at.
const FLOOR_LOOKS: usize = 8;
/// Largest difference of height between the places of a level floor.
const FLATNESS: f32 = 1.0;
/// Room over the head of a borg that jumps under something, at least and at most.
const HEADROOM: [f32; 2] = [20.0, 90.0];
/// Height of the platforms a borg falls beside, at least and at most.
const PLATFORMS: [f32; 2] = [150.0, 600.0];
/// Distance between a borg that falls and the wall it falls along.
const BRINK: f32 = 10.0;
/// How far down the next floor under one is looked for.
const FLOOR_GAP: f32 = 100.0;
/// Highest vertical part of the direction of an upright wall.
const UPRIGHT: f32 = 0.05;
/// Vertical part of the direction of a wall that leans over a borg, at least and at most.
const LEANING: [f32; 2] = [-0.95, -0.2];
const LEVEL: f32 = 0.99;
const JUMP_TICKS: u32 = 40;
/// Ticks in which a borg that has just come does not move yet.
const READY_TICKS: u32 = 30;
const TICKS: u32 = 150;
/// Ticks in which a borg stuck in a corner does not move any more.
const REST_TICKS: usize = 10;
/// How far a borg that is not going anywhere still moves.
const REST: f32 = 3.0;
/// Ticks between two places of a borg that a failure tells.
const LOOK_TICKS: usize = 10;

/// A place on the floor of a stage, next to a part of it.
struct Site {
    feet: Vec3,
    /// The part of the stage.
    crossing: Crossing,
}

/// How a borg goes from a site.
struct Trip {
    /// What it was at each tick.
    states: Vec<UnitState>,
}

impl Trip {
    /// Lets a borg start at a place and act on a command.
    fn new(library: &ContentLibrary, arena: Arena, feet: Vec3, command: impl Fn(u32) -> UnitCommand) -> Self {
        let mut battle = battle_in(library, arena);
        let ninja = UnitSpawn {
            position: feet,
            ..spawn(library, &mut battle, &ninja())
        };
        let ninja = battle.spawn(ninja).expect("a borg that starts");
        let states = (0..TICKS).map(|tick| {
            let before = middle(&battle, ninja);
            battle.advance(|_| command(tick)).expect("no script fails");
            let after = middle(&battle, ninja);
            let crossing = battle.arena().crossing(before, after);
            assert_eq!(crossing, None, "a borg goes from {before} to {after}");
            state(&battle, ninja).clone()
        });
        Self {
            states: states.collect(),
        }
    }

    fn end(&self) -> &UnitState {
        self.states.last().expect("a tick")
    }

    fn touches(&self, is_touched: impl Fn(&UnitState) -> bool) -> bool {
        self.states.iter().any(is_touched)
    }

    /// Where it went.
    fn way(&self) -> Vec<Vec3> {
        self.states
            .iter()
            .step_by(LOOK_TICKS)
            .map(|unit| unit.position)
            .collect()
    }
}

fn state(battle: &Battle, unit: UnitId) -> &UnitState {
    battle.unit(unit).expect("the unit").state()
}

fn middle(battle: &Battle, unit: UnitId) -> Vec3 {
    let unit = battle.unit(unit).expect("the unit");
    let height = unit.profile().borg.body.centre_height;
    unit.state().position + Vec3::Y * height * unit.state().size
}

/// The first stages of a disc that have a site, with this one.
fn sites(library: &ContentLibrary, find: impl Fn(&Arena, Vec3) -> Option<Crossing>) -> Vec<(Arena, Site)> {
    let margins = library.rules.values().next().expect("rules");
    let stages = library.stages.values();
    let found = stages.filter_map(|stage| {
        let arena = Arena::load(&library.assets, stage, margins.into()).expect("a valid stage");
        let site = places(&arena).find_map(|feet| {
            Some(Site {
                feet,
                crossing: find(&arena, feet)?,
            })
        })?;
        Some((arena, site))
    });
    let found: Vec<_> = found.collect();
    assert!(!found.is_empty(), "no stage has such a place");
    found
}

/// Places on the level floors of a stage.
fn places(arena: &Arena) -> impl Iterator<Item = Vec3> {
    let [low, high] = [Vec3::MIN, Vec3::MAX].map(|corner| arena.inside(corner).xz());
    let counts = ((high - low) / STEP).floor();
    let columns = (0..=counts.x as usize).flat_map(move |x| (0..=counts.y as usize).map(move |z| (x, z)));
    columns.flat_map(move |(x, z)| {
        let place = low + Vec2::new(x as f32, z as f32) * STEP;
        let below = move |top: f32| {
            let floor = arena.floor_at(place.x, place.y, top);
            floor.height.is_finite().then_some(floor)
        };
        let floors = std::iter::successors(below(f32::MAX), move |floor| {
            below(floor.height - FLOOR_GAP).filter(|next| next.height < floor.height)
        });
        let level = floors.filter(|floor| floor.normal.y > LEVEL);
        let feet = level.map(move |floor| Vec3::new(place.x, floor.height, place.y));
        feet.filter(|feet| arena.is_inside(*feet))
    })
}

/// The horizontal directions a wall is looked for in.
fn directions() -> impl Iterator<Item = Vec3> {
    (0..DIRECTIONS).map(|number| Heading::from_degrees(number as f32 * 360.0 / DIRECTIONS as f32).vector())
}

fn is_between(value: f32, [least, most]: [f32; 2]) -> bool {
    (least..=most).contains(&value)
}

/// The upright wall a borg would walk to.
fn wall_ahead(arena: &Arena, hip: Vec3, way: Vec3) -> Option<Crossing> {
    let wall = arena.crossing(hip, hip + way * WAY_TO_WALL[1])?;
    let is_far = is_between(hip.distance(wall.place), WAY_TO_WALL);
    let faces = wall.normal.dot(way) < -LEVEL && wall.normal.y.abs() < UPRIGHT;
    let can_come = arena.inside(wall.place) == wall.place && is_level(arena, hip, wall.place);
    (wall.surface == Surface::Wall && is_far && faces && can_come).then_some(wall)
}

/// Whether the floor is level from a place to right before another one.
fn is_level(arena: &Arena, start: Vec3, end: Vec3) -> bool {
    let floor = |place: Vec3| arena.floor_at(place.x, place.z, start.y).height;
    let looks = (0..FLOOR_LOOKS).map(|look| start.lerp(end, look as f32 / FLOOR_LOOKS as f32));
    let height = floor(start);
    looks.map(floor).all(|floor| (floor - height).abs() < FLATNESS)
}

/// The horizontal direction that follows a wall.
fn along(wall: &Crossing) -> Vec3 {
    wall.normal.cross(Vec3::Y).normalize()
}

/// The horizontal direction that goes to a wall and along it as much.
fn aslant(wall: &Crossing) -> Vec3 {
    (along(wall) - wall.normal).normalize()
}

/// Whether nothing is in the way of a borg that walks from a place.
fn is_free(arena: &Arena, hip: Vec3, way: Vec3) -> bool {
    let end = hip + way * FREE_WAY;
    arena.is_inside(end) && arena.crossing(hip, end).is_none() && is_level(arena, hip, end)
}

fn ninja() -> DefinitionId {
    "pl0000".parse().expect("a valid name")
}

fn hip(library: &ContentLibrary) -> Vec3 {
    Vec3::Y * library.borgs[&ninja()].body.hip_height
}

/// Walks towards a direction.
fn walk(way: Vec3) -> UnitCommand {
    UnitCommand {
        stick: Vec2::Y * WALK_TILT,
        view: Heading::of(way.xz()),
        ..UnitCommand::default()
    }
}

/// Jumps as high as possible.
fn jump(tick: u32) -> UnitCommand {
    UnitCommand {
        jump: tick < JUMP_TICKS,
        ..UnitCommand::default()
    }
}

/// What is right over the head of a borg that stands at a place, with room to move around it.
fn over_head(library: &ContentLibrary, arena: &Arena, feet: Vec3) -> Option<Crossing> {
    let head = feet + Vec3::Y * library.borgs[&ninja()].body.height;
    let over = arena.crossing(feet + hip(library), head + Vec3::Y * HEADROOM[1])?;
    let is_open = directions().all(|way| {
        let middle = feet + hip(library);
        arena.crossing(middle, middle + way * WAY_TO_WALL[0]).is_none()
    });
    (over.place.y >= head.y + HEADROOM[0] && is_open).then_some(over)
}

#[test]
fn a_borg_that_jumps_under_a_ceiling_stays_under_it() {
    for library in libraries() {
        let find = |arena: &Arena, feet| {
            over_head(library, arena, feet)
                .filter(|over| over.surface == Surface::Ceiling && over.normal.y < -LEVEL)
        };
        for (arena, site) in sites(library, find) {
            let trip = Trip::new(library, arena, site.feet, jump);
            assert!(trip.touches(|unit| unit.touches_ceiling), "{}", site.feet);
            let end = trip.end();
            let size = trip.states[0].size;
            assert!(end.grounded && end.size == size, "{} {}", end.position, end.size);
        }
    }
}

#[test]
fn a_borg_that_jumps_under_a_leaning_wall_stays_under_it() {
    for library in libraries() {
        let find = |arena: &Arena, feet| {
            over_head(library, arena, feet)
                .filter(|over| over.surface == Surface::Wall && is_between(over.normal.y, LEANING))
        };
        for (arena, site) in sites(library, find) {
            let trip = Trip::new(library, arena, site.feet, jump);
            let end = trip.end();
            assert!(trip.touches(|unit| unit.touches_wall), "{}", site.feet);
            let away = (end.position - site.feet).dot(site.crossing.normal.with_y(0.0));
            assert!(end.grounded && away > 0.0, "{} from {}", end.position, site.feet);
        }
    }
}

#[test]
fn a_borg_that_walks_into_a_wall_goes_along_it() {
    for library in libraries() {
        let find = |arena: &Arena, feet: Vec3| {
            let hip = feet + hip(library);
            directions()
                .filter_map(|way| wall_ahead(arena, hip, way))
                .find(|wall| {
                    let meeting = arena.crossing(hip, hip + aslant(wall) * WALK);
                    let is_same = |meeting: &Crossing| meeting.normal.dot(wall.normal) > LEVEL;
                    meeting.filter(is_same).is_some_and(|meeting| {
                        is_free(arena, meeting.place + wall.normal * ROOM, along(wall))
                    })
                })
        };
        for (arena, site) in sites(library, find) {
            let [along, way] = [along(&site.crossing), aslant(&site.crossing)];
            let ticks = READY_TICKS + (WALK / library.borgs[&ninja()].movement.run.speed) as u32;
            let trip = Trip::new(library, arena, site.feet, |tick| {
                if tick < ticks {
                    walk(way)
                } else {
                    UnitCommand::default()
                }
            });
            assert!(trip.touches(|unit| unit.touches_wall), "{:?}", trip.way());
            let gone = (trip.end().position - site.feet).dot(along);
            let to_wall = site.feet.distance(site.crossing.place.with_y(site.feet.y));
            assert!(
                gone > to_wall,
                "{gone} along a wall at {to_wall} of {}",
                site.feet
            );
        }
    }
}

#[test]
fn a_borg_that_walks_into_a_corner_stays_in_it() {
    for library in libraries() {
        let find = |arena: &Arena, feet: Vec3| {
            let hip = feet + hip(library);
            directions().find_map(|way| {
                let first = wall_ahead(arena, hip, way)?;
                let second = wall_ahead(arena, hip, way.cross(Vec3::Y))?;
                Some(Crossing {
                    normal: (first.normal + second.normal).normalize(),
                    ..first
                })
            })
        };
        for (arena, site) in sites(library, find) {
            let trip = Trip::new(library, arena, site.feet, |_| walk(-site.crossing.normal));
            assert!(trip.touches(|unit| unit.touches_wall), "{}", site.feet);
            let end = trip.end().position;
            let last = &trip.states[trip.states.len() - REST_TICKS..];
            assert!(
                last.iter().all(|unit| unit.position.distance(end) < REST),
                "{end} from {}",
                site.feet
            );
        }
    }
}

#[test]
fn a_borg_that_falls_beside_a_platform_lands_under_it() {
    for library in libraries() {
        let platform = |arena: &Arena, wall: &Crossing| {
            let on_it = wall.place - wall.normal * BRINK;
            arena.floor_at(on_it.x, on_it.z, f32::MAX).height
        };
        let find = |arena: &Arena, feet: Vec3| {
            let hip = feet + hip(library);
            let walls = directions().filter_map(|way| wall_ahead(arena, hip, way));
            let mut platforms = walls.filter(|wall| is_between(platform(arena, wall) - feet.y, PLATFORMS));
            platforms.find(|wall| {
                let brink = Vec3::Y * (platform(arena, wall) - BRINK);
                let [beside, on_it] =
                    [BRINK, -BRINK].map(|way| (wall.place + wall.normal * way).with_y(0.0) + brink);
                let edge = arena.crossing(beside, on_it);
                arena.floor_at(beside.x, beside.z, f32::MAX).height == feet.y
                    && edge.is_some_and(|edge| edge.surface == Surface::Wall)
            })
        };
        for (arena, site) in sites(library, find) {
            let wall = site.crossing;
            let start = (wall.place + wall.normal * BRINK).with_y(platform(&arena, &wall) + BRINK);
            let trip = Trip::new(library, arena, start, |_| UnitCommand::default());
            let end = trip.end();
            let away = (end.position - wall.place).dot(wall.normal);
            assert!(trip.touches(|unit| unit.touches_wall), "{:?}", trip.way());
            assert!(
                end.grounded && (end.position.y - site.feet.y).abs() < 1.0 && away > BRINK,
                "{} from {start}, over {}",
                end.position,
                site.feet
            );
        }
    }
}
