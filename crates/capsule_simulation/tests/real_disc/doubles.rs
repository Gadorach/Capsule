//! A unit that calls a double, which does beside it all that it does.

use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_simulation::input::UnitCommand;

use crate::duel::Duel;
use crate::support::libraries;

/// Borg that has a double.
const NINJA: &str = "pl0003";
/// Farther than it strikes from.
const DISTANCE: f32 = 1200.0;
/// Ticks enough for the longest charge.
const CHARGE_TICKS: u32 = 200;
/// Ticks enough for the double to stand beside the unit.
const CALL_TICKS: u32 = 120;
/// How far the double stands.
const AWAY: f32 = 150.0;

/// The unit once it has called its double.
fn with_double(library: &ContentLibrary) -> Duel {
    let id: DefinitionId = NINJA.parse().expect("a valid name");
    let mut duel = Duel::new(library, &id, DISTANCE);
    assert!(duel.state(duel.fighter).double.is_none());
    duel.run(CHARGE_TICKS, |_| UnitCommand {
        special: true,
        ..UnitCommand::default()
    });
    duel.run(CALL_TICKS, |_| UnitCommand::default());
    duel
}

#[test]
fn a_double_stands_beside_its_unit_and_stays() {
    for library in libraries() {
        let mut duel = with_double(library);
        for _ in 0..CALL_TICKS {
            let unit = duel.battle.unit(duel.fighter).expect("the unit");
            let double = unit.state().double.expect("a double");
            let expected = AWAY * unit.profile().borg.body.scale;
            assert!((double.away.length() - expected).abs() < 0.1, "{double:?}");
            assert!((double.opacity - 1.0).abs() < f32::EPSILON, "{double:?}");
            let posed = unit.pose().double.as_ref().expect("its pose");
            let way = posed.pose.joints()[0].translation - unit.pose().pose.joints()[0].translation;
            assert!((glam::Vec3::from(way) - double.away).length() < 0.1, "{way}");
            duel.run(1, |_| UnitCommand::default());
        }
    }
}

#[test]
fn a_double_shoots_with_its_unit() {
    for library in libraries() {
        let most_shots = |duel: &mut Duel| {
            let mut most = 0;
            for tick in 0..CALL_TICKS {
                duel.run(1, |_| UnitCommand {
                    attack: tick == 0,
                    ..UnitCommand::default()
                });
                most = most.max(duel.battle.projectiles().len());
            }
            most
        };
        let id = NINJA.parse().expect("a valid name");
        assert_eq!(most_shots(&mut Duel::new(library, &id, DISTANCE)), 1);
        assert_eq!(most_shots(&mut with_double(library)), 2);
    }
}
