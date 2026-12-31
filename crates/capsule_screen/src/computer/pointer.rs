use glam::Vec2;

/// Where the mouse is on the picture, and what its main button does.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pointer {
    /// Its place, from -1 at the left and at the bottom to 1 at the right and at the top, or nothing when it is elsewhere.
    place: Option<Vec2>,
    is_down: bool,
    /// Whether the button has been pressed since the last tick.
    is_waiting: bool,
    /// Whether the script reads a press during this tick.
    is_pressed: bool,
    /// Whether the script has asked for the mouse since the last tick.
    is_read: bool,
    /// Whether the script asked for the mouse during the tick before.
    is_followed: bool,
}

impl Pointer {
    /// Goes somewhere else.
    pub const fn go_to(&mut self, place: Option<Vec2>) {
        self.place = place;
    }

    /// Presses the button or releases it.
    pub const fn press(&mut self, is_down: bool) {
        self.is_waiting |= is_down && !self.is_down;
        self.is_down = is_down;
    }

    /// Lets the script read what has happened since the last tick.
    pub(crate) const fn advance(&mut self) {
        self.is_pressed = self.is_waiting;
        self.is_waiting = false;
        self.is_followed = self.is_read;
        self.is_read = false;
    }

    /// Notes that the script asks for the mouse.
    pub(crate) const fn read(&mut self) {
        self.is_read = true;
    }

    /// Whether the clicks are for the script.
    pub(crate) const fn is_followed(&self) -> bool {
        self.is_followed || self.is_read
    }

    /// Its place, if it is on the picture.
    pub(crate) const fn place(&self) -> Option<Vec2> {
        self.place
    }

    /// Whether the button is down.
    pub(crate) const fn is_down(&self) -> bool {
        self.is_down
    }

    /// Whether the button has just been pressed.
    pub(crate) const fn is_pressed(&self) -> bool {
        self.is_pressed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_is_read_once_however_short_it_is() {
        let mut pointer = Pointer::default();
        pointer.press(true);
        pointer.press(false);
        assert!(!pointer.is_pressed());
        pointer.advance();
        assert!(pointer.is_pressed() && !pointer.is_down());
        pointer.advance();
        assert!(!pointer.is_pressed());
        pointer.press(true);
        pointer.advance();
        pointer.press(true);
        pointer.advance();
        assert!(!pointer.is_pressed() && pointer.is_down());
    }

    #[test]
    fn the_clicks_are_for_a_script_as_long_as_it_asks_for_the_mouse() {
        let mut pointer = Pointer::default();
        assert!(!pointer.is_followed());
        pointer.read();
        assert!(pointer.is_followed());
        pointer.advance();
        assert!(pointer.is_followed());
        pointer.advance();
        assert!(!pointer.is_followed());
    }
}
