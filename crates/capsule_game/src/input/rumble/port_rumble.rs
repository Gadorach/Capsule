use std::iter::Peekable;
use std::vec;

use capsule_content::definition::rumble::{RumbleDefinition, RumblePattern, RumbleStep};

/// What one controller does, tick after tick.
#[derive(Debug, Clone, Default)]
pub struct PortRumble {
    /// Steps left of the pattern, the first one being the current one.
    steps: Option<Peekable<vec::IntoIter<RumbleStep>>>,
    /// Ticks the controller has followed patterns for without a pause.
    busy_ticks: u32,
    /// Ticks left of its rest.
    rest_ticks: u32,
    shakes: bool,
}

impl PortRumble {
    /// Follows a pattern from its start, instead of the current one.
    pub fn start(&mut self, pattern: &RumblePattern) {
        self.steps = Some(pattern.steps.clone().into_iter().peekable());
    }

    /// Stops at once.
    pub fn stop(&mut self) {
        self.steps = None;
        self.busy_ticks = 0;
        self.shakes = false;
    }

    /// Whether the controller vibrates.
    pub const fn shakes(&self) -> bool {
        self.shakes
    }

    /// Goes on for one tick; what is asked for during a rest is lost.
    pub fn advance(&mut self, definition: &RumbleDefinition) {
        if self.rest_ticks > 0 {
            self.rest_ticks -= 1;
            self.steps = None;
            return;
        }
        let Some(steps) = &mut self.steps else {
            self.busy_ticks = 0;
            return;
        };
        self.busy_ticks += 1;
        if self.busy_ticks >= definition.longest_ticks {
            self.stop();
            self.rest_ticks = definition.rest_ticks;
            return;
        }
        while steps.next_if(|step| step.ticks == 0).is_some() {}
        let Some(step) = steps.peek_mut() else {
            self.stop();
            return;
        };
        self.shakes = step.shakes;
        step.ticks -= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFINITION: RumbleDefinition = RumbleDefinition {
        longest_ticks: 120,
        rest_ticks: 60,
        rows: Vec::new(),
    };

    fn pattern(steps: &[(bool, u32)]) -> RumblePattern {
        let steps = steps.iter();
        RumblePattern {
            steps: steps
                .map(|&(shakes, ticks)| RumbleStep { shakes, ticks })
                .collect(),
        }
    }

    fn run(rumble: &mut PortRumble, ticks: usize) -> Vec<bool> {
        let run = (0..ticks).map(|_| {
            rumble.advance(&DEFINITION);
            rumble.shakes()
        });
        run.collect()
    }

    #[test]
    fn each_step_lasts_its_ticks() {
        let mut rumble = PortRumble::default();
        rumble.start(&pattern(&[(true, 2), (false, 1), (true, 1)]));
        assert_eq!(run(&mut rumble, 6), [true, true, false, true, false, false]);
    }

    #[test]
    fn a_controller_rests_after_a_long_time() {
        let mut rumble = PortRumble::default();
        let long = pattern(&[(true, 100)]);
        rumble.start(&long);
        assert_eq!(run(&mut rumble, 60).iter().filter(|shakes| **shakes).count(), 60);
        rumble.start(&long);
        assert_eq!(run(&mut rumble, 60).iter().filter(|shakes| **shakes).count(), 59);
        rumble.start(&long);
        assert!(run(&mut rumble, 60).iter().all(|shakes| !shakes));
        rumble.start(&long);
        assert_eq!(run(&mut rumble, 1), [true]);
    }
}
