use capsule_modelling::movement::KeyEdit;

/// The keys that are chosen follow the mouse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct KeyMove {
    /// The frame the mouse was at.
    pub(super) from: f32,
    /// The frame around which the time between them is stretched, or nothing when they only move.
    pub(super) pivot: Option<f32>,
    /// Whether they are let go with the button of the mouse, instead of with a click.
    pub(super) is_held: bool,
}

impl KeyMove {
    /// What it does to the keys once the mouse is at a frame, by whole frames when they only move.
    pub(super) fn edit(&self, frame: f32) -> KeyEdit {
        match self.pivot.filter(|pivot| *pivot != self.from) {
            Some(pivot) => KeyEdit::Move {
                frames: 0.0,
                stretch: ((frame - pivot) / (self.from - pivot)).max(0.0),
                pivot,
            },
            None => KeyEdit::Move {
                frames: (frame - self.from).round(),
                stretch: 1.0,
                pivot: 0.0,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_move_by_whole_frames_or_stretch() {
        let mut moved = KeyMove {
            from: 10.0,
            pivot: None,
            is_held: true,
        };
        let still = KeyEdit::Move {
            frames: 3.0,
            stretch: 1.0,
            pivot: 0.0,
        };
        assert_eq!(moved.edit(13.4), still);
        moved.pivot = Some(5.0);
        let stretched = KeyEdit::Move {
            frames: 0.0,
            stretch: 2.0,
            pivot: 5.0,
        };
        assert_eq!(moved.edit(15.0), stretched);
    }
}
