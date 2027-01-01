use glam::I8Vec2;
use serde::{Deserialize, Serialize};

use super::UnitCommand;
use crate::angle::Heading;

const FULL_TILT: f32 = i8::MAX as f32;
const TURN_STEPS: f32 = 65_536.0 / 360.0;

/// One player's input in Capsule's postcard wire order. Both peers must
/// apply the decoded command, including quantization of the local input.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WrittenTick {
    /// Signed horizontal and vertical stick tilt.
    pub stick: (i8, i8),
    /// Battle controls in protocol order, including the target lock.
    pub asked: u16,
    /// Screen buttons in the order of `ScreenButton::NAMES`.
    pub buttons: u32,
    /// The heading of the player's camera, in 1/65536 turns.
    pub heading: [u8; 2],
}

impl WrittenTick {
    /// Combine a battle command with the screen buttons held in the same tick.
    #[must_use]
    pub fn new(command: UnitCommand, buttons: u32) -> Self {
        let asked = [
            command.jump,
            command.attack,
            command.special,
            command.burst,
            command.next_target,
            command.previous_target,
            command.ally_target,
            command.exchange,
            command.next_reserve,
            command.previous_reserve,
            command.keeps_target,
        ];
        Self {
            stick: (command.stick * FULL_TILT).round().as_i8vec2().into(),
            asked: asked
                .into_iter()
                .enumerate()
                .fold(0, |bits, (place, held)| bits | (u16::from(held) << place)),
            buttons,
            heading: ((command.view.degrees() * TURN_STEPS).round() as i32 as i16).to_le_bytes(),
        }
    }

    /// Recover the controls with a bounded stick even for out-of-range inputs.
    #[must_use]
    pub fn command(&self) -> UnitCommand {
        let stick = I8Vec2::from(self.stick).as_vec2() / FULL_TILT;
        let heading = f32::from(i16::from_le_bytes(self.heading)) / TURN_STEPS;
        let [
            jump,
            attack,
            special,
            burst,
            next_target,
            previous_target,
            ally_target,
            exchange,
            next_reserve,
            previous_reserve,
            keeps_target,
        ] = std::array::from_fn(|place| self.asked >> place & 1 != 0);
        UnitCommand {
            stick: stick.clamp_length_max(1.0),
            view: Heading::from_degrees(heading),
            jump,
            attack,
            special,
            burst,
            next_target,
            previous_target,
            ally_target,
            exchange,
            next_reserve,
            previous_reserve,
            keeps_target,
        }
    }
}
