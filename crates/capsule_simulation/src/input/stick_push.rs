use glam::Vec2;

use super::ControlRules;
use crate::angle::Heading;

/// Follows the pushes of the stick from tick to tick.
///
/// A way of the stick has 1 for the left or -1 for the right, then 1 for ahead or -1 for back.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct StickPush {
    has_left: bool,
    has_reached: bool,
    is_held: bool,
    /// Where a push that may still end started to go.
    start: Vec2,
    /// Where the push nothing has used yet goes.
    way: Vec2,
    /// Ticks before both are forgotten.
    ticks: u32,
}

impl StickPush {
    /// Reads the stick of a new tick.
    pub(super) fn advance(&mut self, stick: Vec2, rules: &ControlRules) {
        if !self.has_left {
            let start = way_from(stick, rules.push.from, rules);
            if start != Vec2::ZERO {
                self.has_left = true;
                self.start = start;
                self.ticks = if start.x == 0.0 {
                    rules.push.ahead_ticks
                } else {
                    rules.push.side_ticks
                };
            }
        }
        if !self.has_reached {
            let end = way_from(stick, rules.push.to, rules);
            if end != Vec2::ZERO {
                self.has_reached = true;
                self.way = end * Vec2::from(end.cmpeq(self.start));
                self.ticks = rules.push.wait_ticks;
            }
        }
        let was_held = std::mem::replace(&mut self.is_held, stick.length() > rules.dead_zone);
        if was_held && !self.is_held {
            self.has_left = false;
            self.has_reached = false;
        }
        if self.ticks > 0 {
            self.ticks -= 1;
            if self.ticks == 0 {
                self.start = Vec2::ZERO;
                self.way = Vec2::ZERO;
            }
        }
    }

    /// Where the push nothing has used yet goes, or nowhere.
    pub(super) const fn way(&self) -> Vec2 {
        self.way
    }

    /// Forgets the push, which a move has used.
    pub(super) const fn spend(&mut self) {
        self.way = Vec2::ZERO;
    }
}

/// Way of a stick that is tilted enough, or nowhere.
fn way_from(stick: Vec2, least_tilt: f32, rules: &ControlRules) -> Vec2 {
    if stick.length() < least_tilt {
        return Vec2::ZERO;
    }
    way_of(stick, rules)
}

/// Way of a tilted stick, along none, one or both of its axes.
pub(super) fn way_of(stick: Vec2, rules: &ControlRules) -> Vec2 {
    let way = heading_of(stick, rules).vector().round();
    Vec2::new(way.x, way.z)
}

/// Turn of a tilted stick from straight ahead.
pub(super) fn heading_of(stick: Vec2, rules: &ControlRules) -> Heading {
    // With Z ahead and Y up, the right of the player is a negative turn.
    Heading::of(Vec2::new(-stick.x, stick.y)).rounded(rules.directions)
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::StickPushDefinition;

    use super::*;

    const RULES: ControlRules = ControlRules {
        dead_zone: 0.4,
        directions: 8,
        push: StickPushDefinition {
            from: 0.3,
            to: 0.7,
            ahead_ticks: 2,
            side_ticks: 3,
            wait_ticks: 5,
        },
        jump_wait_ticks: 5,
    };

    fn ways(sticks: &[(f32, f32)]) -> Vec<(f32, f32)> {
        let mut push = StickPush::default();
        let ways = sticks.iter().map(|&stick| {
            push.advance(stick.into(), &RULES);
            push.way().into()
        });
        ways.collect()
    }

    #[test]
    fn a_push_waits_for_a_short_time() {
        let mut expected = vec![(0.0, 1.0); 4];
        expected.extend([(0.0, 0.0); 3]);
        assert_eq!(ways(&[(0.0, 1.0); 7]), expected);
        let mut released = [(0.0, 0.0); 7];
        released[0] = (0.0, 1.0);
        assert_eq!(ways(&released), expected);
    }

    #[test]
    fn a_slow_tilt_is_no_push() {
        assert_eq!(ways(&[(0.0, 0.5), (0.0, 1.0)])[1], (0.0, 1.0));
        assert_eq!(ways(&[(0.0, 0.5), (0.0, 0.6), (0.0, 1.0)])[2], (0.0, 0.0));
        assert_eq!(ways(&[(-0.5, 0.0), (-0.6, 0.0), (-1.0, 0.0)])[2], (1.0, 0.0));
    }

    #[test]
    fn a_push_goes_where_it_started() {
        assert_eq!(ways(&[(0.0, 0.5), (0.8, 0.8)])[1], (0.0, 1.0));
        assert_eq!(ways(&[(0.0, 0.5), (0.8, 0.0)])[1], (0.0, 0.0));
        assert_eq!(ways(&[(0.8, -0.8)])[0], (-1.0, -1.0));
    }

    #[test]
    fn the_stick_is_released_between_two_pushes() {
        let ahead = (0.0, 1.0);
        let released = (0.0, 0.0);
        let mut sticks = vec![ahead; 6];
        sticks.extend([(0.0, 0.5), ahead, released, ahead]);
        let ways = ways(&sticks);
        assert_eq!(ways[7], released);
        assert_eq!(ways[9], ahead);
    }

    #[test]
    fn a_push_is_used_once() {
        let mut push = StickPush::default();
        push.advance(Vec2::Y, &RULES);
        push.spend();
        push.advance(Vec2::Y, &RULES);
        assert_eq!(push.way(), Vec2::ZERO);
    }
}
