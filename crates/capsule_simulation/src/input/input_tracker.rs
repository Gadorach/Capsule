use capsule_content::definition::StickPushDefinition;

use super::stick_push::{StickPush, heading_of, way_of};
use super::{ReserveStep, TargetAsk, UnitCommand, UnitInput};

/// How the controls are read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlRules {
    /// Tilt under which the stick counts as released.
    pub dead_zone: f32,
    /// Number of directions the stick is rounded to, or 0 for none.
    pub directions: u32,
    /// When the stick is pushed at once.
    pub push: StickPushDefinition,
    /// Ticks a press of the jump button counts for.
    pub jump_wait_ticks: u32,
}

/// Follows the controls of a unit from tick to tick.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct InputTracker {
    input: UnitInput,
    command: UnitCommand,
    push: StickPush,
    /// Ticks the last press of the jump button still counts for.
    jump_ticks: u32,
    /// Whether what is held in the next tick was already.
    forgets_presses: bool,
}

impl InputTracker {
    /// Reads the controls of a new tick.
    pub fn advance(&mut self, command: &UnitCommand, rules: &ControlRules) -> UnitInput {
        let forgets_presses = std::mem::take(&mut self.forgets_presses);
        if forgets_presses {
            self.hold(command);
        }
        let previous = self.input;
        self.input.jump = command.jump;
        self.input.jump_pressed = command.jump && !previous.jump;
        self.jump_ticks = if self.input.jump_pressed {
            rules.jump_wait_ticks
        } else {
            self.jump_ticks.saturating_sub(1)
        };
        self.input.jump_asked = self.jump_ticks > 0;
        self.input.attack = command.attack;
        self.input.attack_pressed = command.attack && !previous.attack;
        self.input.special = command.special;
        self.input.special_pressed = command.special && !previous.special;
        self.input.burst = command.burst;
        self.input.burst_pressed = command.burst && !previous.burst;
        self.input.target_ask = TargetAsk::pressed(&self.command, command);
        self.input.ally_target = command.ally_target;
        self.input.keeps_target = command.keeps_target;
        self.input.exchange = command.exchange;
        self.input.reserve_step = ReserveStep::pressed(&self.command, command);
        self.command = *command;
        self.input.moves = command.stick.length() > rules.dead_zone;
        self.input.view = command.view;
        self.input.side = 0.0;
        self.input.ahead = 0.0;
        if self.input.moves {
            self.input.heading = command.view.turned(heading_of(command.stick, rules).degrees());
            let way = way_of(command.stick, rules);
            self.input.side = way.x;
            self.input.ahead = way.y;
        }
        self.push.advance(command.stick, rules);
        self.input.push = self.push.way();
        self.input.presses = if forgets_presses {
            0
        } else {
            count_presses(&previous, &self.input)
        };
        self.input
    }

    /// Reads the controls of a tick in which nobody plays the unit.
    /// What is to be forgotten stays so until somebody does.
    pub(crate) fn rest(&mut self, rules: &ControlRules) -> UnitInput {
        let forgets_presses = std::mem::take(&mut self.forgets_presses);
        let input = self.advance(&UnitCommand::default(), rules);
        self.forgets_presses = forgets_presses;
        input
    }

    /// Takes what is held in the next tick that is played as what was held before it, so that nothing is pressed then.
    pub(crate) const fn forget_presses(&mut self) {
        self.forgets_presses = true;
    }

    /// Holds the buttons of a command without pressing any.
    const fn hold(&mut self, command: &UnitCommand) {
        self.input.jump = command.jump;
        self.input.attack = command.attack;
        self.input.special = command.special;
        self.input.burst = command.burst;
        self.command = *command;
    }

    /// Forgets the push of the stick, which a move has used.
    pub(crate) const fn spend_push(&mut self) {
        self.push.spend();
    }
}

/// Number of buttons and of ways of the stick that have just been pressed.
fn count_presses(before: &UnitInput, now: &UnitInput) -> u32 {
    let is_new_way = |before: f32, now: f32| now != 0.0 && now != before;
    let presses = [
        now.jump_pressed,
        now.attack_pressed,
        now.special_pressed,
        now.burst_pressed,
        is_new_way(before.side, now.side),
        is_new_way(before.ahead, now.ahead),
    ];
    presses.into_iter().map(u32::from).sum()
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;
    use crate::angle::Heading;

    const RULES: ControlRules = ControlRules {
        dead_zone: 0.3,
        directions: 8,
        push: StickPushDefinition {
            from: 0.2,
            to: 0.7,
            ahead_ticks: 2,
            side_ticks: 3,
            wait_ticks: 20,
        },
        jump_wait_ticks: 3,
    };

    fn stick(x: f32, y: f32) -> UnitCommand {
        UnitCommand {
            stick: Vec2::new(x, y),
            ..UnitCommand::default()
        }
    }

    #[test]
    fn what_is_held_as_the_battle_goes_on_is_not_pressed() {
        let mut tracker = InputTracker::default();
        let held = UnitCommand {
            attack: true,
            next_target: true,
            ..stick(1.0, 0.0)
        };
        tracker.forget_presses();
        // Nobody plays yet.
        tracker.rest(&RULES);
        let first = tracker.advance(&held, &RULES);
        assert!(first.attack && !first.attack_pressed && first.moves);
        assert_eq!((first.target_ask, first.presses), (None, 0));
        assert!(!tracker.advance(&held, &RULES).attack_pressed);
        tracker.rest(&RULES);
        let pressed = tracker.advance(&held, &RULES);
        assert!(pressed.attack_pressed && pressed.target_ask.is_some());
    }

    #[test]
    fn a_push_is_new_until_a_move_uses_it() {
        let mut tracker = InputTracker::default();
        let input = tracker.advance(&stick(1.0, 0.0), &RULES);
        assert!(input.moves_anew());
        assert_eq!(input.push, Vec2::NEG_X);
        assert!(tracker.advance(&stick(1.0, 0.0), &RULES).moves_anew());
        tracker.spend_push();
        let input = tracker.advance(&stick(1.0, 0.0), &RULES);
        assert!(input.moves && !input.moves_anew());
    }

    #[test]
    fn the_sides_of_the_stick_do_not_depend_on_the_view() {
        let mut tracker = InputTracker::default();
        let mut sides = |x, y| {
            let command = UnitCommand {
                view: Heading::from_degrees(70.0),
                ..stick(x, y)
            };
            let input = tracker.advance(&command, &RULES);
            (input.side, input.ahead)
        };
        assert_eq!(sides(-1.0, 0.1), (1.0, 0.0));
        assert_eq!(sides(0.7, -0.7), (-1.0, -1.0));
        assert_eq!(sides(0.0, 0.8), (0.0, 1.0));
        assert_eq!(sides(0.0, 0.1), (0.0, 0.0));
    }

    #[test]
    fn the_stick_is_relative_to_the_view() {
        let mut tracker = InputTracker::default();
        let command = UnitCommand {
            view: Heading::from_degrees(90.0),
            ..stick(1.0, 0.0)
        };
        let input = tracker.advance(&command, &RULES);
        assert!(input.moves);
        assert_eq!(input.heading.degrees(), 0.0);
    }

    #[test]
    fn a_press_of_the_jump_button_counts_for_a_while() {
        let mut tracker = InputTracker::default();
        let jump = UnitCommand {
            jump: true,
            ..UnitCommand::default()
        };
        let asked = [true, false, false, false].map(|is_down| {
            let command = if is_down { jump } else { UnitCommand::default() };
            tracker.advance(&command, &RULES).jump_asked
        });
        assert_eq!(asked, [true, true, true, false]);
    }

    #[test]
    fn buttons_and_ways_of_the_stick_are_counted_when_they_are_pressed() {
        let mut tracker = InputTracker::default();
        let ahead = UnitCommand {
            attack: true,
            ..stick(0.0, 1.0)
        };
        let commands = [ahead, ahead, stick(1.0, 1.0), stick(0.0, 0.0), stick(-1.0, 1.0)];
        let presses = commands.map(|command| tracker.advance(&command, &RULES).presses);
        assert_eq!(presses, [2, 0, 1, 0, 2]);
    }

    #[test]
    fn a_held_button_is_pressed_once() {
        let mut tracker = InputTracker::default();
        let command = UnitCommand {
            jump: true,
            ..UnitCommand::default()
        };
        assert!(tracker.advance(&command, &RULES).jump_pressed);
        assert!(!tracker.advance(&command, &RULES).jump_pressed);
    }
}
