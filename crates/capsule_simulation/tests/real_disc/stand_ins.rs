//! The machine that plays for the players who are not there.

use capsule_content::definition::battle::{BattleEnding, CommanderPlan, Place, StartPlan, TeamPlan};
use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::Battle;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitId;
use glam::Vec3Swizzles as _;

use crate::support::{libraries, member, mission_with};

const BORG: &str = "pl0000";
/// A stage without anything between both borgs.
const STAGE: &str = "st00";
/// A mission whose plan is replaced.
const MISSION: &str = "mission_001";
/// Distance between both borgs.
const GAP: f32 = 3000.0;
/// Ticks in which a machine goes somewhere.
const TICKS: u32 = 600;
/// Ticks until both borgs have arrived.
const ARRIVAL_TICKS: u32 = 300;
/// How far a borg goes at least when somebody plays it.
const FAR: f32 = 300.0;

/// Two players who fight each other, the machine playing for the first one as long as they are not there.
fn duel(library: &ContentLibrary) -> Battle {
    mission_with(library, MISSION, 1, |plan| {
        plan.stage = STAGE.parse().expect("a valid name");
        plan.obstacles = None;
        plan.ending = BattleEnding::default();
        let team = |has_stand_in, x| TeamPlan {
            has_energy: true,
            energy: Some(10_000.0),
            commanders: vec![CommanderPlan {
                is_player: true,
                has_stand_in,
                squad: vec![member(BORG)],
                skill: 15,
                start: StartPlan {
                    place: Place::At([x, 0.0, 0.0]),
                    ..StartPlan::default()
                },
                ..CommanderPlan::default()
            }],
            ..TeamPlan::default()
        };
        plan.teams = vec![team(true, -GAP / 2.0), team(false, GAP / 2.0)];
    })
}

/// How far a borg goes from where it is when nobody touches a controller.
fn way(battle: &mut Battle, unit: UnitId, ticks: u32) -> f32 {
    let place = |battle: &Battle| battle.unit(unit).expect("a borg").state().position.xz();
    let start = place(battle);
    let mut longest: f32 = 0.0;
    for _ in 0..ticks {
        battle
            .advance(|_: UnitId| UnitCommand::default())
            .expect("no script fails");
        longest = longest.max(place(battle).distance(start));
    }
    longest
}

#[test]
fn the_machine_plays_for_a_player_as_long_as_they_are_not_there() {
    for library in libraries() {
        let mut battle = duel(library);
        let ids: Vec<UnitId> = battle.units().map(|(id, _)| id).collect();
        let [absent, other] = ids[..] else {
            panic!("two borgs")
        };
        way(&mut battle, absent, ARRIVAL_TICKS);
        assert!(
            way(&mut battle, absent, TICKS) < FAR,
            "nobody plays a borg whose player is there"
        );

        battle.set_absent(|_| true);
        assert!(way(&mut battle, absent, TICKS) > FAR, "the machine plays");
        // A player whose place nobody takes is awaited.
        let mut battle = duel(library);
        way(&mut battle, other, ARRIVAL_TICKS);
        battle.set_absent(|unit| unit == other);
        assert!(
            way(&mut battle, other, ARRIVAL_TICKS) < FAR,
            "no machine plays for the other one"
        );
    }
}

#[test]
fn a_player_who_comes_back_plays_again() {
    for library in libraries() {
        let mut battle = duel(library);
        let (player, _) = battle.units().next().expect("a borg");
        battle.set_absent(|unit| unit == player);
        way(&mut battle, player, TICKS);
        battle.set_absent(|_| false);
        // What had begun before ends first.
        way(&mut battle, player, ARRIVAL_TICKS);
        assert!(way(&mut battle, player, TICKS) < FAR, "the player does nothing");
    }
}
