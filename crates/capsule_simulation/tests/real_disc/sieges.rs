//! The last battle, whose enemy hides its core behind its towers.

use capsule_content::library::ContentLibrary;
use capsule_simulation::angle::Heading;
use capsule_simulation::battle::{Battle, BattleOutcome};
use capsule_simulation::input::UnitCommand;
use glam::{Vec2, Vec3};

use crate::support::{libraries_with, member, mission, mission_with, with_health};

const LAST_MISSION: &str = "mission_022";
const FORTRESS: &str = "pl0e04";
/// Ticks that are left to each battle.
const LONGEST: u32 = 60_000;

/// The discs, with a fortress that has fewer hit points than the 2000 of the disc, which makes the battles shorter.
///
/// Its towers, its barrier and the shares of its hit points at which it changes what it does stay as they are.
fn libraries(health: u32) -> impl Iterator<Item = ContentLibrary> {
    let libraries = libraries_with("none").into_iter();
    libraries.map(move |library| with_health(library, FORTRESS, health))
}

/// Plays a battle until it is over, and tells who has won.
fn outcome(mut battle: Battle, command: impl Fn(&Battle, u32) -> UnitCommand) -> Option<BattleOutcome> {
    for tick in 0..LONGEST {
        let command = command(&battle, tick);
        battle.advance(|_| command).expect("no script fails");
        if battle.outcome().is_some() {
            break;
        }
    }
    battle.outcome()
}

/// What somebody does with a controller, whose camera looks at what it aims at.
///
/// It goes to the middle of the fortress, first under it and then on it, looks for a tower with the button of the targets, and shoots.
fn hands(battle: &Battle, tick: u32) -> UnitCommand {
    /// Height above which it is on the fortress, then where it stands under it and on it.
    const HEIGHT: f32 = 4800.0;
    const BELOW: Vec3 = Vec3::new(0.0, 550.0, 0.0);
    const ON_TOP: Vec3 = Vec3::new(1600.0, 5700.0, 1600.0);
    /// Distance under which it stays where it is.
    const NEAR: f32 = 250.0;
    /// Ticks from one press of the button of the targets to the next.
    const SEARCH_TICKS: u32 = 30;
    /// Ticks from one shot to the next, during the first of which the button is held.
    const SHOT_TICKS: u32 = 200;
    const HELD_TICKS: u32 = 133;

    let (me, unit) = battle.units().next().expect("the player");
    let position = unit.state().position;
    let place = if position.y > HEIGHT { ON_TOP } else { BELOW };
    let way = (place - position).with_y(0.0);
    let looks = battle
        .place_aimed_at(me)
        .map_or(Vec3::Z, |aimed| aimed - position);
    let view = Heading::of(Vec2::new(looks.x, looks.z));
    let turned = Heading::of(Vec2::new(way.x, way.z)).degrees() - view.degrees();
    let walk = Heading::from_degrees(turned).vector();
    let aims_at_tower = battle
        .thing_aimed_at(me)
        .is_some_and(|thing| thing.name.starts_with("towers"));
    UnitCommand {
        view,
        // The right of someone who looks along Z is the opposite of X.
        stick: if way.length() > NEAR {
            Vec2::new(-walk.x, walk.z)
        } else {
            Vec2::ZERO
        },
        next_target: !aims_at_tower && tick.is_multiple_of(SEARCH_TICKS),
        attack: tick % SHOT_TICKS < HELD_TICKS,
        ..UnitCommand::default()
    }
}

#[test]
fn a_player_wins_the_last_battle_with_the_button_of_the_targets() {
    for library in libraries(400) {
        let battle = mission(&library, LAST_MISSION, &["pl0604"; 9], 1);
        assert_eq!(outcome(battle, hands), Some(BattleOutcome::Won(0)));
    }
}

#[test]
fn the_machine_wins_the_last_battle() {
    /// How well the machine plays in the place of the player.
    const SKILL: u32 = 15;
    for library in libraries(100) {
        let battle = mission_with(&library, LAST_MISSION, 1, |plan| {
            let team = &mut plan.teams[0];
            team.only_players_cost = false;
            let player = &mut team.commanders[0];
            player.is_player = false;
            player.skill = SKILL;
            player.squad = ["pl0604", "pl0618", "pl0102", "pl0403", "pl060a", "pl060c"]
                .map(member)
                .into();
        });
        let nothing = |_: &Battle, _| UnitCommand::default();
        assert_eq!(outcome(battle, nothing), Some(BattleOutcome::Won(0)));
    }
}
