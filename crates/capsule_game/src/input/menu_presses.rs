use std::time::{Duration, Instant};

use capsule_screen::input::{ScreenButton, ScreenButtons};

/// Buttons that do something in the menus.
const BUTTONS: [ScreenButton; 6] = [
    ScreenButton::Up,
    ScreenButton::Down,
    ScreenButton::Left,
    ScreenButton::Right,
    ScreenButton::Confirm,
    ScreenButton::Cancel,
];
/// Those that act again as long as they are down.
const REPEATED: [ScreenButton; 4] = [
    ScreenButton::Up,
    ScreenButton::Down,
    ScreenButton::Left,
    ScreenButton::Right,
];
/// Time a direction is down before it acts again.
const FIRST_WAIT: Duration = Duration::from_millis(400);
/// Time between the next ones.
const NEXT_WAIT: Duration = Duration::from_millis(100);

/// Turns the buttons of the gamepads into presses for the menus.
#[derive(Debug, Clone, Default)]
pub struct MenuPresses {
    before: ScreenButtons,
    /// When the directions that are down act again.
    next: Option<Instant>,
}

impl MenuPresses {
    /// Follows the buttons that are down, and gives those that act now.
    pub fn follow(&mut self, buttons: ScreenButtons, now: Instant) -> Vec<ScreenButton> {
        let before = std::mem::replace(&mut self.before, buttons);
        let is_new = |button: &ScreenButton| buttons.contains(*button) && !before.contains(*button);
        if !REPEATED.iter().any(|button| buttons.contains(*button)) {
            self.next = None;
        } else if REPEATED.iter().any(is_new) {
            self.next = Some(now + FIRST_WAIT);
        }
        let repeats = self.next.is_some_and(|next| next <= now);
        if repeats {
            self.next = Some(now + NEXT_WAIT);
        }
        let acts = |button: &ScreenButton| {
            is_new(button) || (repeats && REPEATED.contains(button) && buttons.contains(*button))
        };
        BUTTONS.into_iter().filter(acts).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_direction_acts_again_and_the_others_only_once() {
        let mut presses = MenuPresses::default();
        let held = ScreenButtons::from_iter([ScreenButton::Down, ScreenButton::Confirm]);
        let beginning = Instant::now();
        let at = |milliseconds| beginning + Duration::from_millis(milliseconds);
        assert_eq!(
            presses.follow(held, at(0)),
            [ScreenButton::Down, ScreenButton::Confirm]
        );
        assert!(presses.follow(held, at(300)).is_empty());
        assert_eq!(presses.follow(held, at(410)), [ScreenButton::Down]);
        assert!(presses.follow(held, at(450)).is_empty());
        assert_eq!(presses.follow(held, at(520)), [ScreenButton::Down]);
        assert!(presses.follow(ScreenButtons::default(), at(700)).is_empty());
        assert_eq!(presses.follow(held, at(710)).len(), 2);
    }
}
