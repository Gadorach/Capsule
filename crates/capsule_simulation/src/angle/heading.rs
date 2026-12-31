use glam::{Vec2, Vec3};

const HALF_TURN: f32 = 180.0;
const FULL_TURN: f32 = 360.0;
/// Smallest change of a direction that follows a target, in degrees.
const STEP: f32 = FULL_TURN / 65536.0;
/// The last whole step before half a turn, which the direction right behind counts as.
const LAST_STEP: f32 = 32767.0;

/// The whole steps of a turn, and how many of them go by in each tick when it is to last `ticks`.
fn whole_steps(turn: f32, ticks: u32) -> (u32, u32) {
    let steps = libm::roundf(turn.abs() / STEP) as u32;
    (steps, steps.checked_div(ticks).unwrap_or_default())
}

/// How much a turn of some degrees that is to last `ticks` turns in each tick, which is a whole number of steps.
pub(crate) fn turn_step(turn: f32, ticks: u32) -> f32 {
    let (_, pace) = whole_steps(turn, ticks);
    pace as f32 * STEP
}

/// Number of ticks such a turn takes, which is over at once when it is too small for a step in each tick.
pub(crate) fn turn_length(turn: f32, ticks: u32) -> u32 {
    match whole_steps(turn, ticks) {
        (_, 0) => 1,
        (steps, pace) => steps.div_ceil(pace),
    }
}

/// A direction on the ground, in degrees: 0 looks along Z and 90 along X.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Heading(f32);

impl Heading {
    /// The direction at an angle.
    #[must_use]
    pub fn from_degrees(degrees: f32) -> Self {
        let turned = degrees.rem_euclid(FULL_TURN);
        Self(if turned > HALF_TURN {
            turned - FULL_TURN
        } else {
            turned
        })
    }

    /// The direction of a movement, on X and Z.
    #[must_use]
    pub fn of(movement: Vec2) -> Self {
        Self::from_degrees(libm::atan2f(movement.x, movement.y).to_degrees())
    }

    /// The angle, above -180 and at most 180.
    #[must_use]
    pub const fn degrees(self) -> f32 {
        self.0
    }

    /// The direction as a vector of length 1.
    #[must_use]
    pub fn vector(self) -> Vec3 {
        let angle = self.0.to_radians();
        Vec3::new(libm::sinf(angle), 0.0, libm::cosf(angle))
    }

    /// The direction once turned.
    #[must_use]
    pub fn turned(self, degrees: f32) -> Self {
        Self::from_degrees(self.0 + degrees)
    }

    /// The shortest turn from this direction to `target`, in degrees.
    #[must_use]
    pub fn turn_to(self, target: Self) -> f32 {
        Self::from_degrees(target.0 - self.0).0
    }

    /// The same direction in whole steps, of which a full turn has 65536 and half a turn one less than its half.
    #[must_use]
    pub(crate) fn in_steps(self) -> Self {
        Self(libm::truncf(self.0 / STEP).min(LAST_STEP) * STEP)
    }

    /// The direction once turned to `target` by at most `limit` degrees.
    ///
    /// It turns to the right to go to the opposite one.
    #[must_use]
    pub fn approached(self, target: Self, limit: f32) -> Self {
        let turn = match self.turn_to(target) {
            HALF_TURN => -HALF_TURN,
            turn => turn,
        };
        // A limit that is not a number does not limit anything.
        if turn.abs() > limit.abs() {
            self.turned(limit.abs().copysign(turn))
        } else {
            target
        }
    }

    /// The nearest of `count` directions spread evenly, or the same direction when `count` is 0.
    #[must_use]
    pub fn rounded(self, count: u32) -> Self {
        if count == 0 {
            return self;
        }
        let step = FULL_TURN / count as f32;
        Self::from_degrees(libm::roundf(self.0 / step) * step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_take_the_shortest_way() {
        let from = Heading::from_degrees(170.0);
        let target = Heading::from_degrees(-170.0);
        assert_eq!(from.turn_to(target), 20.0);
        assert_eq!(from.approached(target, 15.0).degrees(), -175.0);
        assert_eq!(from.approached(target, 90.0), target);
        assert_eq!(from.approached(target, f32::NAN), target);
    }

    #[test]
    fn what_is_right_behind_is_reached_by_the_left_from_ahead_and_by_the_right_from_behind() {
        let (ahead, behind) = (Heading::of(Vec2::Y), Heading::of(Vec2::NEG_Y).in_steps());
        assert_eq!(behind.degrees(), 180.0 - STEP);
        assert_eq!(ahead.approached(behind, 10.0).degrees(), 10.0);
        assert_eq!(behind.approached(ahead, 10.0).degrees(), 170.0 - STEP);
        let sideways = Heading::from_degrees(90.0);
        assert_eq!(
            sideways.approached(Heading::from_degrees(-90.0), 10.0).degrees(),
            80.0
        );
    }

    #[test]
    fn a_heading_and_its_vector_match() {
        for degrees in [0.0, 45.0, 90.0, 135.0, 180.0, -45.0, -120.0] {
            let vector = Heading::from_degrees(degrees).vector();
            let heading = Heading::of(Vec2::new(vector.x, vector.z));
            assert!((heading.degrees() - degrees).abs() < 1e-3, "{degrees}");
        }
    }

    #[test]
    fn a_turn_that_whole_steps_do_not_fill_lasts_longer() {
        // 32768 steps are 16 times 2048 of them.
        assert_eq!(turn_length(180.0, 16), 16);
        assert_eq!(turn_length(-90.0, 15), 16);
        assert_eq!(turn_step(-90.0, 15), 1092.0 * STEP);
        // 20 steps, one in each tick.
        assert_eq!(turn_length(20.0 * STEP, 15), 20);
    }

    #[test]
    fn a_turn_without_a_step_for_each_tick_is_over_at_once() {
        for (turn, ticks) in [(0.0, 15), (14.0 * STEP, 15), (90.0, 0)] {
            assert_eq!((turn_length(turn, ticks), turn_step(turn, ticks)), (1, 0.0));
        }
    }

    #[test]
    fn directions_are_rounded_to_the_nearest() {
        assert_eq!(Heading::from_degrees(50.0).rounded(8).degrees(), 45.0);
        assert_eq!(Heading::from_degrees(-170.0).rounded(8).degrees(), 180.0);
        assert_eq!(Heading::from_degrees(50.0).rounded(0).degrees(), 50.0);
    }
}
