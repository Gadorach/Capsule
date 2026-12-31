use super::{ScreenButton, ScreenButtons};

/// Ticks after which held buttons count as pressed again.
const REPEAT_DELAY: u32 = 36;
/// Ticks between two of these presses.
const REPEAT_INTERVAL: u32 = 6;

/// Tells the buttons that have just been pressed from those that are held.
#[derive(Debug, Clone, Copy, Default)]
pub struct ButtonTracker {
    current: ScreenButtons,
    previous: ScreenButtons,
    /// Ticks since a button has gone down or up.
    unchanged: u32,
    repeats: bool,
    /// Ticks since each button is down, the one it goes down at being the first.
    ticks: [u32; ScreenButton::NAMES.len()],
}

impl ButtonTracker {
    /// Counts the buttons that are already down as held, so that a press on a screen does not act on the next one.
    pub fn new(held: ScreenButtons) -> Self {
        Self {
            previous: held,
            current: held,
            unchanged: 0,
            repeats: false,
            ticks: held.all().map(u32::from),
        }
    }

    /// Follows the buttons for one tick.
    pub fn advance(&mut self, buttons: ScreenButtons) {
        self.previous = std::mem::replace(&mut self.current, buttons);
        self.unchanged = if self.previous == self.current {
            self.unchanged + 1
        } else {
            0
        };
        self.repeats = self.unchanged >= REPEAT_DELAY;
        if self.repeats {
            self.unchanged = REPEAT_DELAY - REPEAT_INTERVAL;
        }
        for (ticks, is_down) in self.ticks.iter_mut().zip(buttons.all()) {
            *ticks = if is_down { ticks.saturating_add(1) } else { 0 };
        }
    }

    /// Whether a button is down.
    pub fn is_held(&self, button: ScreenButton) -> bool {
        self.current.contains(button)
    }

    /// Whether a button has been pressed during the last tick.
    pub fn is_pressed(&self, button: ScreenButton) -> bool {
        self.current.contains(button) && !self.previous.contains(button)
    }

    /// Whether a button has been pressed during the last tick, or held long enough to count again.
    pub fn is_repeated(&self, button: ScreenButton) -> bool {
        self.is_pressed(button) || (self.repeats && self.is_held(button))
    }

    /// Whether a button has been pressed during the last tick, or counts again since it stays down.
    ///
    /// It counts again a `delay` after the press, then at each `interval`, whatever the other buttons do.
    pub fn is_repeated_every(&self, button: ScreenButton, delay: u32, interval: u32) -> bool {
        let late = self.ticks[button as usize].checked_sub(delay.saturating_add(1));
        self.is_pressed(button) || late.is_some_and(|late| late.is_multiple_of(interval.max(1)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_is_pressed_only_once() {
        let confirm = || ScreenButtons::from_iter([ScreenButton::Confirm]);
        let mut tracker = ButtonTracker::new(confirm());
        assert!(tracker.is_held(ScreenButton::Confirm) && !tracker.is_pressed(ScreenButton::Confirm));
        tracker.advance(ScreenButtons::default());
        tracker.advance(confirm());
        assert!(tracker.is_pressed(ScreenButton::Confirm));
        tracker.advance(confirm());
        assert!(!tracker.is_pressed(ScreenButton::Confirm));
    }

    #[test]
    fn a_held_button_counts_again_after_a_while() {
        let down = || ScreenButtons::from_iter([ScreenButton::Down]);
        let mut tracker = ButtonTracker::default();
        let mut presses = Vec::new();
        for tick in 0..50 {
            tracker.advance(down());
            if tracker.is_repeated(ScreenButton::Down) {
                presses.push(tick);
            }
        }
        assert_eq!(presses, [0, 36, 42, 48]);
    }

    #[test]
    fn a_button_counts_again_whatever_the_others_do() {
        let mut tracker = ButtonTracker::default();
        let mut presses = Vec::new();
        for tick in 0..45 {
            let others = (tick % 2 == 0).then_some(ScreenButton::Left);
            tracker.advance(ScreenButtons::from_iter(
                others.into_iter().chain([ScreenButton::Down]),
            ));
            if tracker.is_repeated_every(ScreenButton::Down, 31, 5) {
                presses.push(tick);
            }
        }
        assert_eq!(presses, [0, 31, 36, 41]);
    }
}
