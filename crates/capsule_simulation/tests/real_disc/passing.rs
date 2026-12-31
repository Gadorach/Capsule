//! Units that go through the others.

use capsule_simulation::input::UnitCommand;

use crate::duel::Duel;
use crate::support::libraries;

/// Ticks enough for the longest charge.
const CHARGE_TICKS: u32 = 200;
/// Ticks enough for the attack.
const ATTACK_TICKS: u32 = 200;
/// Distance the attack goes further than.
const REACH: f32 = 600.0;

#[test]
fn a_ninja_that_has_vanished_goes_through_its_target() {
    for library in libraries() {
        let mut duel = Duel::new(library, &"pl0005".parse().expect("a valid name"), REACH);
        let target = duel.state(duel.victim).position;
        let (mut farthest, mut shift) = (f32::MIN, 0.0_f32);
        for tick in 0..CHARGE_TICKS + ATTACK_TICKS {
            duel.run(1, |_| UnitCommand {
                special: tick < CHARGE_TICKS,
                ..UnitCommand::default()
            });
            let fighter = duel.state(duel.fighter);
            if fighter.body.is_passing {
                farthest = farthest.max(fighter.position.z);
                shift = shift.max(duel.state(duel.victim).position.distance(target));
            }
        }
        assert!(
            farthest > target.z,
            "{farthest} instead of more than {}",
            target.z
        );
        assert!(shift < 1.0, "the target has moved by {shift}");
    }
}
