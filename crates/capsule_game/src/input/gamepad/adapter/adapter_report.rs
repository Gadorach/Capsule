use gilrs::Button;

/// Controllers an adapter has room for.
pub const SLOT_COUNT: usize = 4;
/// Bytes that tell what a controller does.
const SLOT_LENGTH: usize = 9;
/// First byte of what the adapter tells of its controllers.
const REPORT_KIND: u8 = 0x21;
/// Bits that are set for a controller with a wire and for one without any.
const CONNECTED: u8 = 0x30;

/// What the controllers of an adapter do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AdapterReport {
    /// Each controller that is there.
    pub controllers: [Option<ControllerReport>; SLOT_COUNT],
}

/// What a controller of the original does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ControllerReport {
    /// A bit for each button.
    buttons: u16,
    /// The stick of the movements, X to the right and Y ahead.
    pub movement: [u8; 2],
    /// The stick of the view, X to the right and Y ahead.
    pub view: [u8; 2],
    /// The left trigger and the right one.
    pub triggers: [u8; 2],
}

/// The place of a trigger among the ones of a controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// The left one.
    Left,
    /// The right one.
    Right,
}

impl AdapterReport {
    /// Reads what the adapter has sent, or nothing when it is something else.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let (kind, slots) = bytes.split_first()?;
        let (slots, rest) = slots.as_chunks::<SLOT_LENGTH>();
        let slots: &[[u8; SLOT_LENGTH]; SLOT_COUNT] = slots.try_into().ok()?;
        (*kind == REPORT_KIND && rest.is_empty()).then(|| Self {
            controllers: slots.map(ControllerReport::read),
        })
    }
}

impl ControllerReport {
    /// The buttons, in the order of their bits, named by their place as those of the other gamepads.
    pub const BUTTONS: [Button; 12] = [
        Button::South,
        Button::West,
        Button::East,
        Button::North,
        Button::DPadLeft,
        Button::DPadRight,
        Button::DPadDown,
        Button::DPadUp,
        Button::Start,
        Button::RightTrigger,
        Button::RightTrigger2,
        Button::LeftTrigger2,
    ];

    fn read(slot: [u8; SLOT_LENGTH]) -> Option<Self> {
        let [state, first, second, side, ahead, turn, tilt, left, right] = slot;
        (state & CONNECTED != 0).then(|| Self {
            buttons: u16::from_le_bytes([first, second]),
            movement: [side, ahead],
            view: [turn, tilt],
            triggers: [left, right],
        })
    }

    /// Whether each of the buttons is down, a trigger only when it is all the way down.
    pub fn pressed(&self) -> [bool; Self::BUTTONS.len()] {
        std::array::from_fn(|button| self.buttons & (1 << button) != 0)
    }
}

impl Trigger {
    /// The trigger of a button, if it is one.
    pub fn of(button: Button) -> Option<Self> {
        match button {
            Button::LeftTrigger2 => Some(Self::Left),
            Button::RightTrigger2 => Some(Self::Right),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A controller with a wire in the first place, one without any in the third.
    const SENT: [u8; 37] = [
        0x21, // The first controller holds A, the left of the cross, Start and Z.
        0x14, 0x11, 0x03, 0x80, 0xe4, 0x7f, 0x81, 0x20, 0xc8, // No second one.
        0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, // The third one holds B, X, Y and both triggers.
        0x22, 0x0e, 0x0c, 0x10, 0x20, 0x30, 0x40, 0x50, 0x60, // No fourth one.
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];

    fn held(controller: &ControllerReport) -> Vec<Button> {
        let buttons = ControllerReport::BUTTONS.into_iter().zip(controller.pressed());
        buttons
            .filter(|(_, is_down)| *is_down)
            .map(|(button, _)| button)
            .collect()
    }

    #[test]
    fn each_controller_is_read_in_its_place() {
        let report = AdapterReport::read(&SENT).expect("a report");
        let [Some(first), None, Some(third), None] = report.controllers else {
            panic!("the first and the third controllers were expected in {report:?}");
        };
        let expected = [
            Button::South,
            Button::DPadLeft,
            Button::Start,
            Button::RightTrigger,
        ];
        assert_eq!(held(&first), expected);
        assert_eq!((first.movement, first.view), ([0x80, 0xe4], [0x7f, 0x81]));
        assert_eq!(first.triggers, [0x20, 0xc8]);
        let expected = [
            Button::West,
            Button::East,
            Button::North,
            Button::RightTrigger2,
            Button::LeftTrigger2,
        ];
        assert_eq!(held(&third), expected);
    }

    #[test]
    fn something_else_is_not_a_report() {
        assert_eq!(AdapterReport::read(&[]), None);
        assert_eq!(AdapterReport::read(&SENT[..SENT.len() - 1]), None);
        let mut other = SENT;
        other[0] = 0;
        assert_eq!(AdapterReport::read(&other), None);
    }
}
