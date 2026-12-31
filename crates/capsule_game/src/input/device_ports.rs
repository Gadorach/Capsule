/// Players of one computer, as many as the console has. The others play from computers of their own.
const PLAYER_COUNT: usize = 4;

/// Tells which player each device belongs to: the gamepads first, in the order they come, then the keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevicePorts<Id> {
    /// The gamepad of each player.
    gamepads: [Option<Id>; PLAYER_COUNT],
    /// The last gamepad each player has had, which comes back to the same player.
    known: [Option<Id>; PLAYER_COUNT],
    /// The player who has the keyboard and nothing else.
    keyboard: Option<usize>,
}

impl<Id: Copy + PartialEq> DevicePorts<Id> {
    /// Shares the devices that are there from the start.
    pub fn new(gamepads: impl IntoIterator<Item = Id>) -> Self {
        let mut ports = Self {
            gamepads: [None; PLAYER_COUNT],
            known: [None; PLAYER_COUNT],
            keyboard: None,
        };
        for gamepad in gamepads {
            ports.connect(gamepad);
        }
        ports.keyboard = ports.free_port();
        ports
    }

    /// Gives a gamepad to the player who had it, or to the first one without any device, or else to the one who has the keyboard.
    ///
    /// The keyboard goes to another player when it was only replacing the gamepad.
    pub fn connect(&mut self, gamepad: Id) {
        if self.gamepads.contains(&Some(gamepad)) {
            return;
        }
        let own = self.known.iter().position(|known| *known == Some(gamepad));
        let own = own.filter(|port| self.gamepads[*port].is_none());
        let Some(port) = own.or_else(|| self.free_port()).or(self.keyboard) else {
            return;
        };
        for known in &mut self.known {
            known.take_if(|other| *other == gamepad);
        }
        self.gamepads[port] = Some(gamepad);
        self.known[port] = Some(gamepad);
        if self.keyboard == Some(port) {
            self.keyboard = self.free_port();
        }
    }

    /// Takes a gamepad back, the keyboard replacing it when nobody has it.
    pub fn disconnect(&mut self, gamepad: Id) {
        for port in &mut self.gamepads {
            port.take_if(|connected| *connected == gamepad);
        }
        self.keyboard = self.keyboard.or_else(|| self.free_port());
    }

    /// The player who has the keyboard, the first one sharing it when every player has a gamepad.
    pub fn keyboard(&self) -> usize {
        self.keyboard.unwrap_or_default()
    }

    /// The player who has a gamepad.
    pub fn gamepad(&self, gamepad: Id) -> Option<usize> {
        self.gamepads.iter().position(|port| *port == Some(gamepad))
    }

    fn free_port(&self) -> Option<usize> {
        let mut ports = self.gamepads.iter().enumerate();
        ports.find_map(|(port, gamepad)| (gamepad.is_none() && self.keyboard != Some(port)).then_some(port))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keyboard_comes_after_the_first_gamepads() {
        let mut ports = DevicePorts::new([10]);
        assert_eq!((ports.gamepad(10), ports.keyboard()), (Some(0), 1));
        ports.connect(11);
        assert_eq!((ports.gamepad(11), ports.keyboard()), (Some(2), 1));
        assert_eq!(DevicePorts::<u8>::new([]).keyboard(), 0);
    }

    #[test]
    fn a_fourth_gamepad_takes_the_place_of_the_keyboard() {
        let mut ports = DevicePorts::new([10, 11, 12]);
        assert_eq!(ports.keyboard(), 3);
        ports.connect(13);
        ports.connect(14);
        assert_eq!((ports.gamepad(13), ports.gamepad(14)), (Some(3), None));
        assert_eq!(ports.keyboard(), 0);
        ports.disconnect(11);
        assert_eq!((ports.gamepad(11), ports.keyboard()), (None, 1));
    }

    #[test]
    fn a_gamepad_comes_back_to_its_player() {
        let mut ports = DevicePorts::new([10, 11]);
        ports.disconnect(10);
        ports.disconnect(11);
        assert_eq!((ports.gamepad(10), ports.gamepad(11)), (None, None));
        ports.connect(11);
        ports.connect(10);
        assert_eq!((ports.gamepad(10), ports.gamepad(11)), (Some(0), Some(1)));
        assert_eq!(ports.keyboard(), 2);
    }

    #[test]
    fn another_gamepad_takes_a_place_that_is_left() {
        let mut ports = DevicePorts::new([10, 11]);
        ports.disconnect(10);
        ports.connect(12);
        ports.connect(10);
        assert_eq!((ports.gamepad(12), ports.gamepad(10)), (Some(0), Some(3)));
        ports.disconnect(10);
        ports.connect(10);
        assert_eq!(ports.gamepad(10), Some(3));
    }

    #[test]
    fn the_keyboard_leaves_the_place_of_a_gamepad_that_comes_back() {
        let mut ports = DevicePorts::new([10, 11, 12, 13]);
        ports.disconnect(11);
        ports.disconnect(12);
        assert_eq!(ports.keyboard(), 1);
        ports.connect(11);
        assert_eq!((ports.gamepad(11), ports.keyboard()), (Some(1), 2));
        ports.connect(12);
        assert_eq!((ports.gamepad(12), ports.keyboard()), (Some(2), 0));
    }
}
