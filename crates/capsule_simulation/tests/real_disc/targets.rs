//! What a unit aims at, and the buttons that change it.

use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::Battle;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitId;
use glam::Vec3;

use crate::duel::attack_every;
use crate::support::{Spawner, battle, libraries};

const NINJA: &str = "pl0000";
const LANDING_TICKS: u32 = 120;
/// Ticks enough for a defeated borg to leave.
const LONGEST_FALL: u32 = 600;

/// A unit, its ally and three enemies, the second enemy being the nearest, who all fall at the first blow.
struct Crowd {
    battle: Battle,
    me: UnitId,
    ally: UnitId,
    enemies: [UnitId; 3],
}

impl Crowd {
    fn new(library: &ContentLibrary) -> Self {
        let mut battle = battle(library);
        let ninja = NINJA.parse().expect("a valid name");
        let mut frail = library.borgs[&ninja].clone();
        frail.health.values_mut().flatten().for_each(|health| *health = 1);
        let mut spawner = Spawner::new(library);
        let mut place = |team, position| {
            let mut unit = spawner.spawn_borg(&battle, &ninja, frail.clone());
            unit.team = team;
            unit.position += position;
            battle.spawn(unit).expect("a borg that starts")
        };
        let mut crowd = Self {
            me: place(0, Vec3::ZERO),
            enemies: [Vec3::X * 900.0, Vec3::Z * 200.0, Vec3::NEG_X * 900.0].map(|at| place(1, at)),
            ally: place(0, Vec3::NEG_Z * 300.0),
            battle,
        };
        crowd.run(LANDING_TICKS, UnitCommand::default());
        crowd
    }

    fn run(&mut self, ticks: u32, command: UnitCommand) {
        let me = self.me;
        for _ in 0..ticks {
            self.battle
                .advance(|unit| {
                    if unit == me {
                        command
                    } else {
                        UnitCommand::default()
                    }
                })
                .expect("no script fails");
        }
    }

    /// Holds a button long enough to be seen, then releases it, and gives the target.
    fn press(&mut self, command: UnitCommand) -> Option<UnitId> {
        self.run(5, command);
        self.run(2, UnitCommand::default());
        self.aimed()
    }

    fn aimed(&self) -> Option<UnitId> {
        let me = self.battle.unit(self.me).expect("the unit");
        me.state().target.map(|target| target.unit)
    }
}

/// Holds a button.
fn holding(change: impl Fn(&mut UnitCommand)) -> UnitCommand {
    let mut command = UnitCommand::default();
    change(&mut command);
    command
}

#[test]
fn the_buttons_go_through_the_enemies_in_order_and_back() {
    let (next, previous) = (
        holding(|command| command.next_target = true),
        holding(|command| command.previous_target = true),
    );
    for library in libraries() {
        let mut crowd = Crowd::new(library);
        let [first, second, third] = crowd.enemies;
        assert_eq!(crowd.aimed(), Some(second), "the nearest one");
        let mut press = |command| crowd.press(command);
        assert_eq!(
            [next, next, next].map(&mut press),
            [third, first, second].map(Some)
        );
        assert_eq!([previous, previous].map(&mut press), [first, third].map(Some));
        let busy = UnitCommand {
            keeps_target: true,
            ..next
        };
        assert_eq!(press(busy), Some(third));
    }
}

#[test]
fn an_ally_is_the_target_for_as_long_as_the_button_is_held() {
    let to_ally = holding(|command| command.ally_target = true);
    for library in libraries() {
        let mut crowd = Crowd::new(library);
        let before = crowd.aimed();
        crowd.run(30, to_ally);
        assert_eq!(crowd.aimed(), Some(crowd.ally));
        let me = crowd.battle.unit(crowd.me).expect("the unit");
        assert!(me.state().target.is_some_and(|target| target.is_ally));
        crowd.run(2, UnitCommand::default());
        assert_eq!(crowd.aimed(), before);
    }
}

#[test]
fn a_defeated_enemy_stays_the_target_until_it_has_left() {
    for library in libraries() {
        let mut crowd = Crowd::new(library);
        let near = crowd.enemies[1];
        let state = |crowd: &Crowd| crowd.battle.unit(near).expect("the enemy").state().clone();
        let falls = (0..LONGEST_FALL).any(|tick| {
            crowd.run(1, attack_every(30)(tick));
            state(&crowd).is_defeated
        });
        assert!(falls, "{:?}", state(&crowd));
        while !state(&crowd).is_gone {
            assert_eq!(crowd.aimed(), Some(near));
            crowd.run(1, UnitCommand::default());
        }
        crowd.run(2, UnitCommand::default());
        assert!(
            crowd
                .aimed()
                .is_some_and(|aimed| aimed != near && aimed != crowd.ally)
        );
    }
}
