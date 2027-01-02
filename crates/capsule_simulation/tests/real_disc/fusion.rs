//! Two borgs that become one instead of bursting.

use std::collections::BTreeSet;

use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::{Battle, BattleEvent, UnitSpawn};
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::{UnitId, UnitState};
use glam::{Vec2, Vec3, Vec3Swizzles as _};

use crate::duel::attack_every;
use crate::support::{WALK_TILT, battle, libraries_with, spawn};

const RED: &str = "pl0600";
const BLUE: &str = "pl0601";
const NINJA: &str = "pl0000";
const FUSED_TICKS: u32 = 240;
const LANDING_TICKS: u32 = 120;
const LONGEST_FIGHT: u32 = 1200;
/// Ticks enough for the two to turn, to fly to each other and to become one.
const LONGEST_MEETING: u32 = 600;
/// Ticks enough for the borg they become to show itself.
const LONGEST_SHOW: u32 = 300;
/// Ticks enough for a carried borg to let a shot go.
const RIDER_SHOT_TICKS: u32 = 30;
/// Ticks enough for the attack of a carried borg to end.
const RIDER_REST_TICKS: u32 = 60;
/// Distance at which a borg strikes.
const CLOSE: f32 = 150.0;
/// Hit points a few attacks take.
const FEW_HIT_POINTS: u32 = 20;

/// Two borgs of a team and an enemy close to the first one.
struct Pair {
    battle: Battle,
    first: UnitId,
    second: UnitId,
    enemy: UnitId,
    /// What has been seen besides them.
    effects: BTreeSet<String>,
}

impl Pair {
    fn new(library: &ContentLibrary, borgs: [&str; 2], change: impl Fn(&mut UnitSpawn)) -> Self {
        let mut battle = battle(library);
        let mut place = |borg: &str, team, position| {
            let mut unit = spawn(library, &mut battle, &borg.parse().expect("a valid name"));
            unit.team = team;
            unit.position += position;
            if team == 0 {
                change(&mut unit);
            }
            battle.spawn(unit).expect("a borg that starts")
        };
        let mut pair = Self {
            first: place(borgs[0], 0, Vec3::ZERO),
            second: place(borgs[1], 0, Vec3::X * 900.0),
            enemy: place(NINJA, 1, Vec3::Z * 200.0),
            battle,
            effects: BTreeSet::new(),
        };
        pair.run(LANDING_TICKS, |_, _| UnitCommand::default());
        pair
    }

    /// Brings another borg to their team, close to the enemy.
    fn join(&mut self, library: &ContentLibrary, borg: &str) -> UnitId {
        let id = borg.parse().expect("a valid name");
        let mut unit = spawn(library, &mut self.battle, &id);
        unit.position += Vec3::new(CLOSE, 0.0, 200.0);
        let unit = self.battle.spawn(unit).expect("a borg that starts");
        self.run(LANDING_TICKS, |_, _| UnitCommand::default());
        unit
    }

    fn run(&mut self, ticks: u32, command: impl Fn(UnitId, u32) -> UnitCommand) {
        for tick in 0..ticks {
            self.battle
                .advance(|unit| command(unit, tick))
                .expect("no script fails");
            let effects = self.battle.effects().iter();
            self.effects.extend(effects.map(|effect| effect.id.to_string()));
        }
    }

    /// Lets one of the two strike until their team can burst.
    fn fill_gauge(&mut self, striker: UnitId) {
        let is_full = (0..LONGEST_FIGHT).any(|tick| {
            self.run(1, |unit, _| {
                if unit == striker {
                    attack_every(30)(tick)
                } else {
                    UnitCommand::default()
                }
            });
            self.battle.teams()[&0].burst.is_ready()
        });
        assert!(is_full, "{:?}", self.battle.teams());
        self.run(LANDING_TICKS, |_, _| UnitCommand::default());
    }

    /// Makes the first borg and its partner one, and lets the borg they become show itself.
    fn unite(&mut self) {
        let (first, enemy) = (self.first, self.enemy);
        let own = self.borg(first);
        self.fill_gauge(first);
        self.run(1, |unit, _| asking(unit != enemy));
        let meets = (0..LONGEST_MEETING).any(|_| {
            self.run(1, |_, _| UnitCommand::default());
            self.borg(first) != own
        });
        assert!(meets, "{:?}", self.state(first).body.action);
        self.show();
    }

    fn state(&self, unit: UnitId) -> &UnitState {
        self.battle.unit(unit).expect("the unit").state()
    }

    /// Lets the two show what they have become, and tells how long the others wait.
    fn show(&mut self) -> u32 {
        let mut ticks = 0;
        while ticks < LONGEST_SHOW && self.battle.stands_still() {
            self.run(1, |_, _| UnitCommand::default());
            ticks += 1;
        }
        ticks
    }

    fn borg(&self, unit: UnitId) -> String {
        self.battle.unit(unit).expect("the unit").profile().id.to_string()
    }

    fn borgs(&self) -> [String; 2] {
        [self.first, self.second].map(|unit| self.borg(unit))
    }
}

/// The rules of the disc with a burst that comes soon and a fusion that ends soon.
fn hasty(mut library: ContentLibrary) -> ContentLibrary {
    for rules in library.rules.values_mut() {
        rules.burst.full = 10.0;
        rules.fusion.ticks = FUSED_TICKS;
    }
    library
}

/// Walks to a unit, then strikes it now and then.
fn hunt(prey: &UnitState, hunter: &UnitState, tick: u32) -> UnitCommand {
    let way = (prey.position - hunter.position).xz();
    let is_near = way.length() < CLOSE;
    UnitCommand {
        stick: if is_near {
            Vec2::ZERO
        } else {
            Vec2::new(-way.x, way.y).normalize() * WALK_TILT
        },
        attack: is_near && tick.is_multiple_of(30),
        ..UnitCommand::default()
    }
}

/// Asks for the burst at a tick.
fn asking(is_now: bool) -> UnitCommand {
    UnitCommand {
        burst: is_now,
        ..UnitCommand::default()
    }
}

#[test]
fn two_borgs_that_burst_together_are_one_until_the_burst_ends() {
    const LEVELS: [i32; 2] = [3, 8];
    for library in libraries_with("none").into_iter().map(hasty) {
        let mut pair = Pair::new(&library, [RED, BLUE], |unit| {
            unit.level = LEVELS[usize::from(unit.profile.id.as_str() == BLUE)];
        });
        let (first, second) = (pair.first, pair.second);
        pair.fill_gauge(first);
        let health = [first, second].map(|unit| pair.state(unit).health);
        let mut fades = 0;
        for tick in 0..5 {
            pair.run(1, |unit, _| {
                asking(unit == first && tick == 0 || unit == second && tick == 3)
            });
            let events = pair.battle.events().iter();
            fades += events
                .filter(|event| matches!(event, BattleEvent::LightsFaded { .. }))
                .count();
        }
        assert_eq!(fades, 1);
        assert!(!pair.state(first).is_bursting && !pair.battle.teams()[&0].burst.is_active());
        let still = pair.state(pair.enemy).position;
        let meets = (0..LONGEST_MEETING).any(|_| {
            let enemy = pair.enemy;
            pair.run(1, |unit, _| UnitCommand {
                stick: if unit == enemy { Vec2::Y } else { Vec2::ZERO },
                ..UnitCommand::default()
            });
            assert!(pair.battle.stands_still());
            pair.borg(first) != RED
        });
        assert!(
            meets,
            "{:?} {:?}",
            pair.state(first).body.action,
            pair.state(first).fusion_step
        );
        assert_eq!(pair.borgs(), ["pl0602", "pl0602_as_pl0603"]);
        assert_eq!(pair.state(first).health, health.iter().sum::<f32>());
        // Both have half of the sum of their levels as long as they are one.
        assert_eq!([first, second].map(|unit| pair.state(unit).level), [5, 5]);
        let ticks = pair.show();
        assert!((20..LONGEST_SHOW).contains(&ticks), "{ticks} ticks");
        assert_eq!(pair.state(pair.enemy).position, still);
        assert!(pair.effects.contains("fusion_flash"), "{:?}", pair.effects);
        assert!(!pair.effects.contains("parting_flash"), "{:?}", pair.effects);

        let start = pair.state(first).position;
        let enemy = pair.enemy;
        pair.run(FUSED_TICKS / 2, |unit, tick| UnitCommand {
            stick: Vec2::X * if unit == first { WALK_TILT } else { -WALK_TILT },
            attack: unit == enemy && tick % 30 == 0,
            ..UnitCommand::default()
        });
        let [driver, rider] = [first, second].map(|unit| pair.state(unit));
        assert!(driver.position.x < start.x - 200.0 || driver.position.x > start.x + 200.0);
        assert_eq!((rider.position, rider.health), (driver.position, driver.health));
        assert!(rider.is_carried && !driver.is_carried);
        assert_eq!(
            [first, second].map(|unit| pair.battle.leader(unit)),
            [None, Some(first)]
        );
        let target = pair.state(pair.enemy).target.expect("a target");
        assert_eq!(target.unit, first);

        let share = driver.health / driver.maximum_health;
        pair.run(FUSED_TICKS, |_, _| UnitCommand::default());
        assert_eq!(pair.borgs(), [RED, BLUE]);
        assert_eq!([first, second].map(|unit| pair.state(unit).level), LEVELS);
        assert!(pair.effects.contains("parting_flash"), "{:?}", pair.effects);
        assert_eq!(pair.battle.leader(second), None);
        for unit in [first, second] {
            let state = pair.state(unit);
            assert!(!state.is_carried && state.partner.is_none());
            let left = state.health / state.maximum_health;
            assert!((left - share).abs() < 0.02, "{left} is not {share}");
        }
        let apart = pair.state(first).position.distance(pair.state(second).position);
        assert!(apart > 1.0, "the two are at the same place");
    }
}

#[test]
fn every_pair_becomes_its_borg_and_comes_apart() {
    for library in libraries_with("none").into_iter().map(hasty) {
        let pairs = library.borgs.iter().flat_map(|(first, borg)| {
            let fusion = borg.fusion.iter().filter(|fusion| fusion.leads);
            fusion.flat_map(move |fusion| {
                fusion
                    .with
                    .iter()
                    .map(move |(second, into)| (first, second, into))
            })
        });
        let mut count = 0;
        for (one, other, into) in pairs {
            let own = [one, other].map(ToString::to_string);
            let mut pair = Pair::new(&library, own.each_ref().map(String::as_str), |_| ());
            let (first, second) = (pair.first, pair.second);
            for id in [first, second] {
                let member = pair.battle.unit(id).unwrap();
                for form in [&member.profile().id, &into.into, &into.rider] {
                    assert!(member.prepared_forms().any(|p| &p.id == form), "{own:?}: {form}");
                }
            }
            let striker = pair.join(&library, NINJA);
            pair.fill_gauge(striker);
            pair.run(1, |unit, _| asking(unit == first || unit == second));
            let meets = (0..LONGEST_MEETING).any(|_| {
                pair.run(1, |_, _| UnitCommand::default());
                pair.borg(first) != own[0]
            });
            let steps = [first, second].map(|unit| (pair.state(unit).fusion_step, pair.state(unit).position));
            assert!(meets, "{own:?} are still at {steps:?}");
            assert_eq!(pair.borgs(), [&into.into, &into.rider].map(ToString::to_string));
            let ticks = pair.show();
            assert!(ticks < LONGEST_SHOW, "{own:?} show themselves for ever");
            pair.run(FUSED_TICKS * 2, |unit, tick| UnitCommand {
                attack: unit == first && tick % 60 == 0 || unit == second && tick % 60 == 30,
                special: unit == second && tick % 60 == 0,
                ..UnitCommand::default()
            });
            assert_eq!(pair.borgs(), own);
            count += 1;
        }
        assert!(count > 0, "no pair on this disc");
    }
}

#[test]
fn a_borg_that_another_one_moves_shoots_from_it() {
    let presses = [
        UnitCommand {
            attack: true,
            ..UnitCommand::default()
        },
        UnitCommand {
            special: true,
            ..UnitCommand::default()
        },
    ];
    for library in libraries_with("none").into_iter().map(hasty) {
        let mut pair = Pair::new(&library, [RED, BLUE], |_| ());
        pair.unite();
        let rider = pair.second;
        for press in presses {
            pair.run(1, |unit, _| {
                if unit == rider {
                    press
                } else {
                    UnitCommand::default()
                }
            });
            let mut has_attacked = false;
            let shoots = (0..RIDER_SHOT_TICKS).any(|_| {
                let state = pair.state(rider);
                let mut layers = std::iter::once(&state.body).chain(&state.upper);
                has_attacked |= layers.any(|layer| layer.action == "carried_attack");
                pair.run(1, |_, _| UnitCommand::default());
                pair.battle.projectiles().iter().any(|thing| thing.owner == rider)
            });
            assert!(has_attacked && shoots, "{press:?}: {:?}", pair.state(rider).body);
            pair.run(RIDER_REST_TICKS, |_, _| UnitCommand::default());
        }
    }
}

#[test]
fn both_borgs_are_lost_with_the_one_they_have_become() {
    for mut library in libraries_with("none").into_iter().map(hasty) {
        for rules in library.rules.values_mut() {
            rules.fusion.ticks = LONGEST_FIGHT * 2;
        }
        let costs = [RED, BLUE].map(|id| {
            let borg = library
                .borgs
                .get_mut(&id.parse::<DefinitionId>().expect("a valid name"))
                .expect("a borg of the disc");
            for health in borg.health.values_mut().flatten() {
                *health = FEW_HIT_POINTS;
            }
            borg.energy_cost[&borg.default_colour] as f32
        });
        let mut pair = Pair::new(&library, [RED, BLUE], |_| ());
        let (first, second, enemy) = (pair.first, pair.second, pair.enemy);
        pair.unite();

        let mut defeats = Vec::new();
        for tick in 0..LONGEST_FIGHT {
            let command = hunt(pair.state(first), pair.state(enemy), tick);
            pair.run(1, |unit, _| {
                if unit == enemy {
                    command
                } else {
                    UnitCommand::default()
                }
            });
            let events = pair.battle.events().iter();
            defeats.extend(events.filter_map(|event| match event {
                BattleEvent::Defeated { unit, by, cost } => Some((*unit, *by, *cost)),
                _ => None,
            }));
            if !defeats.is_empty() {
                break;
            }
        }
        assert_eq!(
            defeats,
            [(first, Some(enemy), costs[0]), (second, Some(enemy), costs[1])]
        );
        for (unit, id) in [(first, RED), (second, BLUE)] {
            let unit = pair.battle.unit(unit).expect("the unit");
            assert_eq!(unit.first_borg().borg.to_string(), id);
        }
    }
}

#[test]
fn a_player_moves_the_borg_it_becomes_with_an_ally_the_machine_plays() {
    for library in libraries_with("none").into_iter().map(hasty) {
        let mind = library.minds.keys().next().expect("a mind").clone();
        let mut pair = Pair::new(&library, [RED, BLUE], |unit| {
            if unit.profile.id.to_string() == RED {
                unit.mind = Some(mind.clone());
            }
        });
        let (first, second) = (pair.first, pair.second);
        pair.fill_gauge(second);
        let meets = (0..LONGEST_MEETING * 2).any(|tick| {
            pair.run(1, |unit, _| asking(unit == second && tick % 60 == 0));
            pair.borg(second) != BLUE
        });
        assert!(meets, "{:?}", pair.state(first).body.action);
        assert_eq!(pair.borgs(), ["pl0602_as_pl0603", "pl0602"]);
    }
}
