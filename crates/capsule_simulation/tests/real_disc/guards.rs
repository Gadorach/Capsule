//! The shields of the knights.

use capsule_content::definition::borg::BorgDefinition;
use capsule_content::definition::borg::combat::{Shape, SwingHit, SwingShell, SwingSpan, Volume};
use capsule_content::library::ContentLibrary;
use capsule_simulation::angle::Heading;
use capsule_simulation::battle::Battle;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitId;
use glam::Vec3;

use crate::support::{Spawner, battle, libraries};

/// Borg that shoots from afar.
const SOLDIER: &str = "pl0000";
/// Knights that hold a shield.
const SHIELD_BEARERS: [&str; 11] = [
    "pl0200", "pl0203", "pl0205", "pl0206", "pl0207", "pl0208", "pl0209", "pl020a", "pl020c", "pl020e",
    "pl020f",
];
/// Knight that throws its shield.
const THROWER: &str = "pl0200";
/// Knight that never steps back behind its shield.
const STEADY_KNIGHT: &str = "pl0205";
const STEPS_BACK: &str = "flinch";
const DISTANCE: f32 = 600.0;
const LANDING_TICKS: u32 = 120;
const ATTACK_PERIOD: u32 = 20;
const LONGEST_TICKS: u32 = 900;
/// Radius of a volume that covers a whole unit.
const WHOLE_UNIT: f32 = 300.0;

/// A volume all around a unit, which guards it.
fn cover(strike: &str) -> SwingShell {
    SwingShell {
        hit: SwingHit {
            strike: strike.to_owned(),
            volume: Volume {
                joint: None,
                centre: [0.0; 3],
                shape: Shape::Sphere { radius: WHOLE_UNIT },
            },
            span: SwingSpan::default(),
            strikes_only_units: false,
        },
        guards: true,
        is_target: false,
        is_passed_over: false,
        is_untouchable: false,
    }
}

/// Makes the shields of a borg as wide as a wall, without making them thicker.
fn spread_shields(borg: &mut BorgDefinition) {
    for guard in borg.parts.values().filter_map(|part| part.guard.as_ref()) {
        for shell in borg.shells.get_mut(guard).expect("the volumes of the shield") {
            if let Shape::Cylinder { radius, .. } = &mut shell.hit.volume.shape {
                *radius = WHOLE_UNIT;
            }
        }
    }
}

/// Makes the shields of a borg cover it from every side.
fn widen_shields(borg: &mut BorgDefinition) {
    for guard in borg.parts.values().filter_map(|part| part.guard.as_ref()) {
        let shells = borg.shells.get_mut(guard).expect("the volumes of the shield");
        let strike = shells[0].hit.strike.clone();
        *shells = vec![cover(&strike)];
    }
}

/// Leaves a borg without anything that guards it.
fn drop_shields(borg: &mut BorgDefinition) {
    for part in borg.parts.values_mut() {
        part.guard = None;
    }
}

/// A unit that shoots at another one, which has been changed.
struct Siege {
    battle: Battle,
    shooter: UnitId,
    target: UnitId,
}

impl Siege {
    fn new(library: &ContentLibrary, target: &str, change: impl Fn(&mut BorgDefinition)) -> Self {
        Self::facing(library, target, change, Heading::default())
    }

    /// The same with a target that looks in some direction, the shooter being behind it by default.
    fn facing(
        library: &ContentLibrary,
        target: &str,
        change: impl Fn(&mut BorgDefinition),
        facing: Heading,
    ) -> Self {
        let mut battle = battle(library);
        let mut spawner = Spawner::new(library);
        let shooter = SOLDIER.parse().expect("a valid name");
        let shooter = spawner.spawn(&mut battle, &shooter);
        let id = target.parse().expect("a valid name");
        let mut borg = library.borgs[&id].clone();
        change(&mut borg);
        let mut target = spawner.spawn_borg(&battle, &id, borg);
        target.team = 1;
        target.position += Vec3::Z * DISTANCE;
        target.facing = facing;
        let shooter = battle.spawn(shooter).expect("a borg that starts");
        let target = battle.spawn(target).expect("a borg that starts");
        let mut siege = Self {
            battle,
            shooter,
            target,
        };
        for _ in 0..LANDING_TICKS {
            siege.advance(false);
        }
        siege
    }

    /// Lets a tick pass, in which the shooter may shoot.
    fn advance(&mut self, shoots: bool) {
        let shooter = self.shooter;
        let command = |unit| UnitCommand {
            attack: unit == shooter && shoots,
            ..UnitCommand::default()
        };
        self.battle.advance(command).expect("no script fails");
    }

    /// Lets a tick pass while the target throws its shield as soon as it can.
    fn throw(&mut self, shoots: bool) {
        let (shooter, target) = (self.shooter, self.target);
        let command = |unit| UnitCommand {
            attack: unit == shooter && shoots,
            special: unit == target && shoots,
            ..UnitCommand::default()
        };
        self.battle.advance(command).expect("no script fails");
    }

    fn health(&self) -> f32 {
        self.battle.unit(self.target).expect("the target").state().health
    }

    fn action(&self) -> &str {
        &self
            .battle
            .unit(self.target)
            .expect("the target")
            .state()
            .body
            .action
    }

    fn poise(&self) -> f32 {
        self.battle.unit(self.target).expect("the target").state().poise
    }

    fn gathered(&self) -> f32 {
        self.battle.teams()[&0].burst.gathered
    }
}

#[test]
fn the_knights_hold_their_shield() {
    for library in libraries() {
        let holds_shield = |borg: &BorgDefinition| {
            let mut guards = borg.parts.values().filter_map(|part| part.guard.as_ref());
            guards.any(|guard| borg.shells[guard].iter().any(|shell| shell.guards))
        };
        let bearers = library.borgs.iter().filter(|(_, borg)| holds_shield(borg));
        let bearers: Vec<_> = bearers.map(|(id, _)| id.to_string()).collect();
        assert_eq!(bearers, SHIELD_BEARERS);
    }
}

#[test]
fn a_shield_stops_everything_until_it_gives_way() {
    for library in libraries() {
        let mut siege = Siege::new(library, THROWER, widen_shields);
        let (health, poise) = (siege.health(), siege.poise());
        let mut has_stepped_back = false;
        for tick in 0..LONGEST_TICKS {
            siege.advance(tick % ATTACK_PERIOD == 0);
            assert_eq!(siege.gathered(), 0.0, "a hit on a shield gives nothing");
            assert_eq!(siege.health(), health);
            assert_eq!(siege.poise(), poise);
            has_stepped_back |= siege.action() == STEPS_BACK;
        }
        assert!(has_stepped_back, "the shield gives way");
    }
}

#[test]
fn a_shield_only_stops_what_comes_at_its_front() {
    for library in libraries() {
        let taken = [Heading::default(), Heading::from_degrees(180.0)].map(|facing| {
            let mut siege = Siege::facing(library, THROWER, spread_shields, facing);
            let health = siege.health();
            siege.advance(true);
            for _ in 0..LANDING_TICKS {
                siege.advance(false);
            }
            health - siege.health()
        });
        assert!(taken[0] > 0.0, "the shot goes through the back of the shield");
        assert_eq!(taken[1], 0.0, "the shield stops it");
    }
}

#[test]
fn a_steady_knight_never_steps_back() {
    for library in libraries() {
        let [guarded, bare] = [widen_shields, drop_shields].map(|change: fn(&mut BorgDefinition)| {
            let mut siege = Siege::new(library, STEADY_KNIGHT, change);
            let health = siege.health();
            let mut has_stepped_back = false;
            for tick in 0..LONGEST_TICKS {
                siege.advance(tick % ATTACK_PERIOD == 0);
                has_stepped_back |= siege.action() == STEPS_BACK;
            }
            (health - siege.health(), has_stepped_back)
        });
        assert_eq!(guarded, (0.0, false));
        assert!(bare.0 > 0.0, "the shots reach the place of the knight");
    }
}

#[test]
fn a_thrown_shield_guards_nothing() {
    for library in libraries() {
        let mut siege = Siege::new(library, THROWER, widen_shields);
        let health = siege.health();
        for tick in 0..LONGEST_TICKS {
            siege.throw(tick % ATTACK_PERIOD == 0);
        }
        assert!(
            siege.health() < health,
            "the hits go through while the shield is away"
        );
    }
}
