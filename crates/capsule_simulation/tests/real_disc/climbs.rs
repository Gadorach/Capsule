//! What becomes of a borg that its own wire pulls up a cliff, whether it is struck meanwhile or not.

use capsule_content::definition::borg::BorgDefinition;
use capsule_content::library::ContentLibrary;
use capsule_model::collision::{CollisionMesh, CollisionTriangle};
use capsule_simulation::angle::Heading;
use capsule_simulation::arena::{Arena, ArenaSurfaces};
use capsule_simulation::battle::Battle;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::{UnitId, UnitState};
use glam::{Vec2, Vec3};

use crate::edges::{SIZE, level, surfaces};
use crate::support::{Spawner, battle_in, libraries};

/// A borg that lays a wire, then goes back along it.
const CLIMBER: &str = "pl0301";
/// A borg whose shot is strong enough to throw another one that is in the air.
const GUNNER: &str = "pl0400";
/// Name of the wire in the borg that lays it.
const WIRE: &str = "wire";
/// A cliff, and one that takes longer to climb than any throw lasts when the wire pulls slowly.
const CLIFF: f32 = 500.0;
const HIGH_CLIFF: f32 = 6000.0;
const SLOW_PULL: f64 = 10.0;
/// Distances from the edge at which the wire starts on the cliff: from the second one, it hardly goes up.
const START: f32 = 300.0;
const FAR_START: f32 = 1400.0;
/// Where the one that shoots stands below: beside the way of the climber, which its shot throws against the cliff.
const GUNNER_PLACE: [f32; 2] = [600.0, 700.0];
/// How near the cliff the climber comes back to it.
const FOOT: f32 = 100.0;
/// How deep the climber has fallen when it calls its wire in the air.
const DEPTH: f32 = 50.0;
/// Ticks after which the climber stands on the floor.
const STANDING_TICKS: u32 = 100;
/// Ticks the climber takes at most to walk down and come back to the cliff.
const LONGEST_WALK: u32 = 1200;
/// Ticks between the moment the climber stops and the one when it bends its wire.
const REST_TICKS: u32 = 30;
/// Ticks between the two times it presses the button, which calls the wire back instead of bending it again.
const CALL_TICKS: u32 = 8;
/// Ticks a climb lasts at most when nothing prevents it.
const CLIMB_TICKS: u32 = 300;
/// How long a throw lasts at most, that of a borg that nothing can hit when it is pulled, and what stops it for a while.
const THROW_TICKS: i64 = 300;
const PULLED_THROW_TICKS: i64 = 240;
const STOPPED_TICKS: i64 = 20;

/// A high floor, a low one and the wall between them.
///
/// The wall is a single piece that goes far beyond the floors, as the side of a piece can hold a borg.
fn cliff(height: f32) -> Arena {
    let wall = CollisionTriangle {
        corners: [
            Vec3::new(0.0, -6.0 * height, 0.0),
            Vec3::new(-3.0 * SIZE, 0.0, 0.0),
            Vec3::new(3.0 * SIZE, 0.0, 0.0),
        ],
        normal: Vec3::Z,
    };
    let floor = [level(0.0, [-SIZE, 0.0]), level(-height, [0.0, SIZE])];
    Arena::new(ArenaSurfaces {
        walls: CollisionMesh::new(vec![wall]),
        ..surfaces(CollisionMesh::new(floor.into_iter().flatten().collect()))
    })
}

/// A borg whose wire starts at the top of a cliff, and another one at its foot that can shoot it.
struct Climb {
    height: f32,
    battle: Battle,
    climber: UnitId,
    gunner: UnitId,
}

impl Climb {
    /// A climber at some distance from the edge of a cliff, where it has laid its wire.
    fn new(library: &ContentLibrary, height: f32, start: f32) -> Self {
        let climber = library.borgs[&CLIMBER.parse().expect("a valid name")].clone();
        Self::with(library, climber, height, start)
    }

    /// The same with a borg that is not quite the usual one.
    fn with(library: &ContentLibrary, borg: BorgDefinition, height: f32, start: f32) -> Self {
        let mut battle = battle_in(library, cliff(height));
        let mut spawner = Spawner::new(library);
        let climber = CLIMBER.parse().expect("a valid name");
        let mut climber = spawner.spawn_borg(&battle, &climber, borg);
        let mut gunner = spawner.spawn(&mut battle, &GUNNER.parse().expect("a valid name"));
        climber.position = -Vec3::Z * start;
        climber.facing = Heading::of(Vec2::Y);
        climber.team = 1;
        gunner.position = Vec3::new(GUNNER_PLACE[0], -height, GUNNER_PLACE[1]);
        gunner.facing = Heading::of(-Vec2::from(GUNNER_PLACE));
        let climber = battle.spawn(climber).expect("a new unit");
        let gunner = battle.spawn(gunner).expect("a new unit");
        let mut climb = Self {
            height,
            battle,
            climber,
            gunner,
        };
        for _ in 0..STANDING_TICKS {
            climb.advance(UnitCommand::default(), false);
        }
        climb.advance(press(), false);
        climb
    }

    fn state(&self) -> &UnitState {
        self.battle.unit(self.climber).expect("the climber").state()
    }

    fn has_wire(&self) -> bool {
        self.battle.projectiles().iter().any(|shot| shot.name == WIRE)
    }

    /// Goes on for a tick, in which the climber may do something and the other one may shoot.
    fn advance(&mut self, climber: UnitCommand, shoots: bool) {
        let gunner = UnitCommand {
            attack: shoots,
            ..UnitCommand::default()
        };
        let command = |unit| if unit == self.gunner { gunner } else { climber };
        self.battle.advance(command).expect("a valid battle");
    }

    /// Walks off the cliff until something is so, going back to it once it is on the lower floor.
    fn walk_until(&mut self, is_there: impl Fn(&UnitState) -> bool) {
        let mut ticks = 0;
        while !is_there(self.state()) {
            assert!(ticks < LONGEST_WALK, "{}", self.state().position);
            let is_down = self.state().grounded && self.state().position.y < 0.0;
            let walk = UnitCommand {
                stick: if is_down { -Vec2::Y } else { Vec2::Y },
                view: Heading::of(Vec2::Y),
                ..UnitCommand::default()
            };
            self.advance(walk, false);
            ticks += 1;
        }
        assert!(self.has_wire());
    }

    /// Comes to the foot of the cliff.
    fn come_to_the_foot(&mut self) {
        let floor = -self.height;
        self.walk_until(|state| state.grounded && state.position.y <= floor && state.position.z < FOOT);
    }

    /// Calls the wire, and comes to the moment when it pulls the climber.
    fn call(&mut self) {
        self.advance(press(), false);
        for _ in 1..CALL_TICKS {
            self.advance(UnitCommand::default(), false);
        }
        self.advance(press(), false);
    }
}

/// Everywhere the climber goes until its wire is back, with its speed upwards.
fn climbed(climb: &mut Climb) -> Vec<(Vec3, f32)> {
    let mut places = Vec::new();
    while climb.has_wire() {
        let state = climb.state();
        places.push((state.position, state.vertical_speed));
        assert!(places.len() < CLIMB_TICKS as usize, "{:?}", places.last());
        climb.advance(UnitCommand::default(), false);
    }
    places
}

/// The button that lays the wire, bends it and calls it back.
fn press() -> UnitCommand {
    UnitCommand {
        special: true,
        ..UnitCommand::default()
    }
}

/// How long the climber stays thrown when it is struck during a slow climb, with another balance than usual if there is any.
fn throw_ticks(library: &ContentLibrary, balance: Option<f32>) -> i64 {
    let mut borg = library.borgs[&CLIMBER.parse().expect("a valid name")].clone();
    borg.resilience.balance = balance.unwrap_or(borg.resilience.balance);
    let wire = borg.projectiles.get_mut(WIRE).expect("a wire");
    wire.extra.insert("pull".to_owned(), SLOW_PULL.into());
    let mut climb = Climb::with(library, borg, HIGH_CLIFF, START);
    climb.come_to_the_foot();
    for _ in 0..REST_TICKS {
        climb.advance(UnitCommand::default(), false);
    }
    climb.call();
    let is_thrown = |climb: &Climb| climb.state().body.role == "knockdown";
    for tick in 0..CLIMB_TICKS {
        if is_thrown(&climb) {
            break;
        }
        climb.advance(UnitCommand::default(), tick == 0);
    }
    assert!(is_thrown(&climb), "{}", climb.state().body.role);
    let mut ticks = 0;
    while is_thrown(&climb) && ticks < THROW_TICKS * 2 {
        assert!(climb.has_wire());
        ticks = climb.state().reaction_ticks;
        climb.advance(UnitCommand::default(), false);
    }
    assert_eq!(climb.state().body.role, "fall", "after {ticks} ticks");
    ticks
}

#[test]
fn a_wire_takes_its_borg_back_up_a_cliff() {
    for library in libraries() {
        let mut climb = Climb::new(library, CLIFF, START);
        climb.come_to_the_foot();
        climb.call();
        let places = climbed(&mut climb);
        // Only the wire takes it up: it leaves the ground without any speed of its own.
        let speeds = places.iter().map(|(_, speed)| *speed);
        let fastest = speeds.fold(f32::MIN, f32::max);
        assert!(fastest <= 0.0, "{fastest}");
        let place = climb.state().position;
        assert!(place.y > -1.0 && place.z < 0.0, "{place}");
    }
}

#[test]
fn a_wire_takes_its_borg_up_a_cliff_that_is_long_to_climb() {
    for library in libraries() {
        let mut climb = Climb::new(library, HIGH_CLIFF, START);
        climb.come_to_the_foot();
        climb.call();
        climbed(&mut climb);
        let place = climb.state().position;
        assert!(place.y > -1.0 && place.z < 0.0, "{place}");
    }
}

#[test]
fn a_wire_stops_the_fall_of_its_borg() {
    for library in libraries() {
        let mut climb = Climb::new(library, CLIFF, FAR_START);
        climb.walk_until(|state| state.position.y < -DEPTH);
        climb.call();
        assert!(!climb.state().grounded);
        let places = climbed(&mut climb);
        // The wire no longer holds it only once it is as high as where the wire goes.
        let falls = places.windows(2).map(|pair| pair[0].0.y - pair[1].0.y);
        let fall = falls.fold(f32::MIN, f32::max);
        assert!(fall < 1.0, "{fall}");
        let place = climb.state().position;
        assert!(place.y > -1.0 && place.z < 0.0, "{place}");
    }
}

#[test]
fn a_borg_struck_during_its_climb_finds_its_balance() {
    for library in libraries() {
        let ticks = throw_ticks(library, None);
        assert!(
            (THROW_TICKS..THROW_TICKS + STOPPED_TICKS).contains(&ticks),
            "{ticks}"
        );
        // The first hit is too much for its balance, and nothing strikes it again until it is on its feet.
        let ticks = throw_ticks(library, Some(1.0));
        assert!(
            (PULLED_THROW_TICKS..PULLED_THROW_TICKS + STOPPED_TICKS).contains(&ticks),
            "{ticks}"
        );
    }
}
