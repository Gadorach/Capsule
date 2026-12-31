use serde::{Deserialize, Serialize};

/// How far a head turns one way or the other for a target aside, in degrees.
///
/// Each pair gives the side of the negative angles first: right, or up.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeadSweep {
    /// Angles of the target the head turns the farthest for.
    pub seen: [f32; 2],
    /// Farthest turns.
    pub turned: [f32; 2],
}

impl HeadSweep {
    /// The turn of the head for a target at an angle, which grows with the angle up to the farthest one.
    #[must_use]
    pub fn turn_for(&self, angle: f32) -> f32 {
        let side = usize::from(angle > 0.0);
        let share = (angle / self.seen[side]).abs().min(1.0);
        self.turned[side] * share
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SWEEP: HeadSweep = HeadSweep {
        seen: [-100.0, 50.0],
        turned: [-80.0, 10.0],
    };

    #[test]
    fn a_head_turns_by_a_share_of_the_angle_of_its_target() {
        let turns = [-50.0, 0.0, 25.0].map(|angle| SWEEP.turn_for(angle));
        assert_eq!(turns, [-40.0, 0.0, 5.0]);
    }

    #[test]
    fn a_head_is_limited_on_each_side() {
        assert_eq!([-170.0, 170.0].map(|angle| SWEEP.turn_for(angle)), [-80.0, 10.0]);
    }

    #[test]
    fn a_head_that_never_turns_stays_ahead() {
        let still = HeadSweep {
            seen: [0.0; 2],
            turned: [0.0; 2],
        };
        assert!(
            [-20.0, 0.0, 20.0]
                .iter()
                .all(|&angle| still.turn_for(angle).abs() < f32::EPSILON)
        );
    }
}
