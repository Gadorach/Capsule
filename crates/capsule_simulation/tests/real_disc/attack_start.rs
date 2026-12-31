use capsule_simulation::angle::Heading;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitState;
use glam::Vec2;

use crate::duel::Duel;
use crate::support::WALK_TILT;

/// Ticks the stick is let go for between two pushes that make a step.
const TAP_GAP: std::ops::RangeInclusive<u32> = 3..=5;
/// Ticks a borg takes at most to be ready.
const LONGEST_START: u32 = 200;

/// What a borg does when it starts an attack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AttackStart {
    Standing,
    Running,
    Stepping,
    Landing,
    Airborne,
    Boosting,
}

impl AttackStart {
    /// Makes the fighter of a duel do it.
    pub(crate) fn reach(self, duel: &mut Duel) {
        let mut waited = 0;
        while !self.is_reached(waited, duel.state(duel.fighter)) {
            assert!(waited < LONGEST_START, "it is never {self:?}");
            let command = self.command(waited, duel.state(duel.fighter));
            duel.run(1, |_| command);
            waited += 1;
        }
    }

    /// What the player holds to be there.
    pub(crate) fn command(self, tick: u32, unit: &UnitState) -> UnitCommand {
        let steps = |from: u32| f32::from(u8::from(tick >= from && !TAP_GAP.contains(&(tick - from))));
        let (tilt, jumps) = match self {
            Self::Standing => (0.0, false),
            Self::Running => (WALK_TILT, false),
            Self::Stepping => (steps(0), false),
            Self::Landing => (0.0, tick < 8),
            Self::Airborne => (0.0, tick < 20),
            Self::Boosting => (steps(30), true),
        };
        let to_target =
            |point: glam::Vec3| Heading::of(Vec2::new(point.x - unit.position.x, point.z - unit.position.z));
        UnitCommand {
            stick: Vec2::Y * tilt,
            jump: jumps,
            view: unit.target.map_or(unit.facing, |target| to_target(target.point)),
            ..UnitCommand::default()
        }
    }

    pub(crate) fn is_reached(self, tick: u32, unit: &UnitState) -> bool {
        let stance = unit.body.stance.as_str();
        match self {
            Self::Standing => tick > 2,
            Self::Running => stance == "running" && tick > 20,
            Self::Stepping => stance == "stepping",
            Self::Landing => stance == "landing",
            Self::Airborne => stance == "airborne" && tick > 25,
            Self::Boosting => stance == "boosting" && unit.body.ticks > 4,
        }
    }
}
