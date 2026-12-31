//! A team that has hit enough bursts.

use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::BattleEvent;
use capsule_simulation::input::UnitCommand;
use glam::Vec2;

use crate::duel::{Duel, attack_every};
use crate::support::{WALK_TILT, libraries_with};

const NINJA: &str = "pl0000";
const BURST_TICKS: u32 = 90;
const LONGEST_FIGHT: u32 = 600;
const RUN_TICKS: u32 = 60;
/// Ticks a player looks at the burst of the team before anything moves again.
const SHOW_TICKS: usize = 119;

fn asking(burst: bool) -> UnitCommand {
    UnitCommand {
        burst,
        ..UnitCommand::default()
    }
}

/// The rules of the disc with a burst that comes soon.
fn hasty(mut library: ContentLibrary) -> ContentLibrary {
    for rules in library.rules.values_mut() {
        rules.burst.full = 10.0;
        rules.burst.ticks = BURST_TICKS;
    }
    library
}

/// Ticks nobody moves while a team shows its burst.
fn shown_ticks(duel: &mut Duel) -> usize {
    let place = |duel: &Duel| duel.state(duel.fighter).position;
    let start = place(duel);
    let mut asks_for_camera = false;
    let ticks = (0..LONGEST_FIGHT).take_while(|_| {
        duel.run(1, |_| UnitCommand {
            stick: Vec2::NEG_Y * WALK_TILT,
            ..UnitCommand::default()
        });
        let asked = |event: &BattleEvent| matches!(event, BattleEvent::CameraAsked { unit, .. } if *unit == duel.fighter);
        asks_for_camera |= duel.battle.events().iter().any(asked);
        duel.battle.stands_still() && place(duel) == start
    });
    let ticks = ticks.count();
    assert!(asks_for_camera && !duel.battle.stands_still());
    ticks
}

/// How far a unit runs away from the other one.
fn distance_run(duel: &mut Duel) -> f32 {
    let start = duel.state(duel.fighter).position;
    duel.run(RUN_TICKS, |_| UnitCommand {
        stick: Vec2::NEG_Y * WALK_TILT,
        ..UnitCommand::default()
    });
    start.distance(duel.state(duel.fighter).position)
}

#[test]
fn a_team_bursts_once_its_hits_have_filled_its_gauge() {
    for library in libraries_with("none").into_iter().map(hasty) {
        let ninja = NINJA.parse().expect("a valid name");
        let mut slow = Duel::new(&library, &ninja, 1500.0);
        let usual = distance_run(&mut slow);

        let mut duel = Duel::new(&library, &ninja, 200.0);
        duel.run(3, |tick| asking(tick == 0));
        assert!(!duel.state(duel.fighter).is_bursting);
        let fills = (0..LONGEST_FIGHT).any(|tick| {
            duel.run(1, |_| attack_every(30)(tick));
            duel.battle.teams()[&0].burst.is_ready()
        });
        assert!(fills, "{:?}", duel.battle.teams());
        assert_eq!(duel.battle.teams()[&1].burst.gathered, 0.0);
        while duel.state(duel.fighter).body.stance != "standing" {
            duel.run(1, |_| UnitCommand::default());
        }
        duel.run(1, |_| asking(true));
        let events = duel.battle.events();
        assert!(events.contains(&BattleEvent::Burst { team: 0 }), "{events:?}");
        assert!(duel.state(duel.fighter).is_bursting && !duel.state(duel.victim).is_bursting);
        assert_eq!(shown_ticks(&mut duel), SHOW_TICKS);
        for effect in ["power_gathering", "power_burst", "power_flash", "power_glints"] {
            assert!(duel.effects.contains(effect), "{effect}: {:?}", duel.effects);
        }
        let hastened = distance_run(&mut duel);
        assert!(hastened > usual * 1.4, "{hastened} is not much more than {usual}");
        duel.run(BURST_TICKS, |_| UnitCommand::default());
        assert!(!duel.state(duel.fighter).is_bursting);
        assert_eq!(duel.battle.teams()[&0].burst.gathered, 0.0);
    }
}
