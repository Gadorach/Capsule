use serde::{Deserialize, Serialize};

use super::ScreenButton;

const _: () = assert!(ScreenButton::NAMES.len() <= u32::BITS as usize);

/// The buttons that are down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ScreenButtons([bool; ScreenButton::NAMES.len()]);

impl ScreenButtons {
    /// Screen controls in Capsule's `WrittenTick` wire order.
    #[must_use]
    pub fn bits(self) -> u32 {
        self.0
            .into_iter()
            .enumerate()
            .fold(0, |bits, (i, down)| bits | (u32::from(down) << i))
    }

    /// Reads the known buttons, ignoring unused high bits.
    #[must_use]
    pub fn from_bits(bits: u32) -> Self {
        Self(std::array::from_fn(|i| bits >> i & 1 != 0))
    }

    /// Whether a button is down.
    #[must_use]
    pub const fn contains(self, button: ScreenButton) -> bool {
        self.0[button as usize]
    }

    /// Whether each button is down, in the order of their names.
    pub(super) const fn all(self) -> [bool; ScreenButton::NAMES.len()] {
        self.0
    }

    /// The buttons down here or there.
    #[must_use]
    pub fn or(self, other: Self) -> Self {
        Self(std::array::from_fn(|button| self.0[button] || other.0[button]))
    }
}

impl FromIterator<ScreenButton> for ScreenButtons {
    fn from_iter<I: IntoIterator<Item = ScreenButton>>(buttons: I) -> Self {
        let mut down = Self::default();
        down.extend(buttons);
        down
    }
}

impl Extend<ScreenButton> for ScreenButtons {
    fn extend<I: IntoIterator<Item = ScreenButton>>(&mut self, buttons: I) {
        for button in buttons {
            self.0[button as usize] = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_button_has_its_own_place() {
        for (place, (name, button)) in ScreenButton::NAMES.into_iter().enumerate() {
            assert_eq!(button as usize, place, "{name}");
            let buttons = ScreenButtons::from_iter([button]);
            assert_eq!(buttons.bits(), 1 << place);
            assert_eq!(ScreenButtons::from_bits(buttons.bits()), buttons);
        }
    }

    #[test]
    fn buttons_add_up() {
        let up = ScreenButtons::from_iter([ScreenButton::Up]);
        let both = up.or(ScreenButtons::from_iter([ScreenButton::Confirm]));
        assert!(both.contains(ScreenButton::Up) && both.contains(ScreenButton::Confirm));
        assert!(!both.contains(ScreenButton::Down));
    }
}
