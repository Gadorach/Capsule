use super::UnitInput;

/// The buttons that have just been pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Presses {
    jump: bool,
    attack: bool,
    special: bool,
    burst: bool,
    count: u32,
}

impl Presses {
    /// The same buttons, and the ones an input presses.
    pub(crate) const fn or(self, input: UnitInput) -> Self {
        Self {
            jump: self.jump || input.jump_pressed,
            attack: self.attack || input.attack_pressed,
            special: self.special || input.special_pressed,
            burst: self.burst || input.burst_pressed,
            count: self.count + input.presses,
        }
    }
}

impl UnitInput {
    /// The same input with more buttons that have just been pressed.
    pub(crate) const fn with_presses(self, presses: Presses) -> Self {
        self.pressing(presses.or(self))
    }

    /// The same input once the buttons it presses have been seen.
    pub(crate) fn held(self) -> Self {
        self.pressing(Presses::default())
    }

    const fn pressing(self, presses: Presses) -> Self {
        Self {
            jump_pressed: presses.jump,
            attack_pressed: presses.attack,
            special_pressed: presses.special,
            burst_pressed: presses.burst,
            presses: presses.count,
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_nobody_has_seen_is_kept() {
        let pressed = UnitInput {
            jump: true,
            jump_pressed: true,
            ..UnitInput::default()
        };
        let held = pressed.held();
        assert!(held.jump && !held.jump_pressed);
        let missed = Presses::default().or(pressed);
        let later = held.with_presses(missed);
        assert!(later.jump_pressed && !later.attack_pressed);
    }
}
