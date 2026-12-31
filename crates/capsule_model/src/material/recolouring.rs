use capsule_disc::bytes::ByteView;
use glam::Vec3;
use serde::{Deserialize, Serialize};

use super::ColourInput;
use super::encode::colour_bytes;
use crate::DecodeError;
use crate::hsd::ArchiveWriter;

const OPERATION: usize = 0x00;
const BIAS: usize = 0x02;
const SCALE: usize = 0x04;
const CLAMP: usize = 0x06;
const INPUTS: usize = 0x08;
const CONSTANT: usize = 0x10;
const FIRST_REGISTER: usize = 0x14;
const SECOND_REGISTER: usize = 0x18;
const ACTIVE: usize = 0x1c;
const SIZE: usize = 0x20;
const ALPHA_INPUTS: usize = 0x0c;
/// The settings replace the colour of the texture.
const ACTIVE_COLOUR: u32 = 1 << 30;

const OPERATION_ADD: u8 = 0;
const OPERATION_SUBTRACT: u8 = 1;

/// What is added, by its code.
const BIASES: [(u8, f32); 3] = [(0, 0.0), (1, 0.5), (2, -0.5)];
/// What the result is multiplied by, by its code.
const SCALES: [(u8, f32); 4] = [(0, 1.0), (1, 2.0), (2, 4.0), (3, 0.5)];
/// Nothing but the opacity of the texture, which the equation of the opacities adds to a mix of nothing.
const ALPHA_OF_THE_TEXTURE: [u8; 4] = [7, 7, 7, 4];

const BYTE_LIMIT: f32 = u8::MAX as f32;

/// An equation that turns the colours of a texture into others, before its layer is applied.
///
/// The result is the last input, plus or minus a mix of the first two by the third.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recolouring {
    /// The two colours to mix, the share of the second one, and the colour the mix is added to.
    pub inputs: [ColourInput; 4],
    /// Value of the constant.
    pub constant: Vec3,
    /// Values of the registers.
    pub registers: [Vec3; 2],
    /// 1 to add the mix, or -1 to subtract it.
    pub sign: f32,
    /// Added to the result.
    pub bias: f32,
    /// Multiplies the result.
    pub scale: f32,
    /// Whether the result is kept between 0 and 1.
    pub is_clamped: bool,
}

impl Recolouring {
    /// Writes the equation, whose opacity is the one of the texture, and tells where it is.
    pub(super) fn write(&self, writer: &mut ArchiveWriter) -> usize {
        let place = writer.structure(SIZE);
        let first_code = |codes: &[(u8, f32)], value: f32| {
            let same = codes.iter().find(|(_, own)| *own == value);
            same.map_or(0, |(code, _)| *code)
        };
        let operation = if self.sign < 0.0 {
            OPERATION_SUBTRACT
        } else {
            OPERATION_ADD
        };
        writer.set(place + OPERATION, [operation]);
        writer.set(place + BIAS, [first_code(&BIASES, self.bias)]);
        writer.set(place + SCALE, [first_code(&SCALES, self.scale)]);
        writer.set(place + CLAMP, [u8::from(self.is_clamped)]);
        writer.set(place + INPUTS, self.inputs.map(ColourInput::code));
        writer.set(place + ALPHA_INPUTS, ALPHA_OF_THE_TEXTURE);
        writer.set(place + CONSTANT, colour_bytes(self.constant));
        writer.set(place + FIRST_REGISTER, colour_bytes(self.registers[0]));
        writer.set(place + SECOND_REGISTER, colour_bytes(self.registers[1]));
        writer.set(place + ACTIVE, ACTIVE_COLOUR.to_be_bytes());
        place
    }

    /// Reads the equation at `offset`, or nothing when it does not change the colours.
    pub(super) fn read(data: ByteView, offset: usize) -> Result<Option<Self>, DecodeError> {
        if data.u32(offset + ACTIVE)? & ACTIVE_COLOUR == 0 {
            return Ok(None);
        }
        let input = |position: usize| {
            let input = data.u8(offset + INPUTS + position)?;
            ColourInput::from_code(input).ok_or(DecodeError::UnsupportedColourInput { input })
        };
        Ok(Some(Self {
            inputs: [input(0)?, input(1)?, input(2)?, input(3)?],
            constant: colour(data, offset + CONSTANT)?,
            registers: [
                colour(data, offset + FIRST_REGISTER)?,
                colour(data, offset + SECOND_REGISTER)?,
            ],
            sign: match data.u8(offset + OPERATION)? {
                OPERATION_ADD => 1.0,
                OPERATION_SUBTRACT => -1.0,
                operation => return Err(DecodeError::UnsupportedColourOperation { operation }),
            },
            bias: value_of(&BIASES, data.u8(offset + BIAS)?).unwrap_or(0.0),
            scale: value_of(&SCALES, data.u8(offset + SCALE)?).unwrap_or(1.0),
            is_clamped: data.u8(offset + CLAMP)? != 0,
        }))
    }
}

/// What the code of a setting stands for.
fn value_of(codes: &[(u8, f32)], code: u8) -> Option<f32> {
    let same = codes.iter().find(|(own, _)| *own == code);
    same.map(|(_, value)| *value)
}

fn colour(data: ByteView, offset: usize) -> Result<Vec3, DecodeError> {
    let [red, green, blue, _] = data.u32(offset)?.to_be_bytes();
    Ok(Vec3::new(red.into(), green.into(), blue.into()) / BYTE_LIMIT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(operation: u8, inputs: [u8; 4], constant: u32, first: u32) -> Vec<u8> {
        let mut settings = vec![operation, 0, 0, 0, 0, 0, 1, 1];
        settings.extend(inputs);
        settings.extend([7; 4]);
        for word in [constant, first, 0, ACTIVE_COLOUR] {
            settings.extend(word.to_be_bytes());
        }
        settings
    }

    #[test]
    fn the_equation_keeps_its_inputs_and_colours() {
        let settings = settings(
            OPERATION_SUBTRACT,
            [0x85, 0x80, 0x08, 0x0f],
            0xffff_ff00,
            0x00ff_0000,
        );
        let recolouring = Recolouring::read(ByteView::new(&settings), 0)
            .expect("valid settings")
            .expect("active settings");
        assert_eq!(
            recolouring.inputs,
            [
                ColourInput::FirstRegister,
                ColourInput::Constant,
                ColourInput::Texture,
                ColourInput::Zero
            ]
        );
        assert_eq!(recolouring.constant, Vec3::ONE);
        assert_eq!(recolouring.registers, [Vec3::Y, Vec3::ZERO]);
        assert_eq!(recolouring.sign, -1.0);
        assert!(recolouring.is_clamped);
    }

    #[test]
    fn an_unknown_input_is_an_error() {
        let settings = settings(OPERATION_ADD, [0x01, 0x0f, 0x0f, 0x0f], 0, 0);
        assert!(matches!(
            Recolouring::read(ByteView::new(&settings), 0),
            Err(DecodeError::UnsupportedColourInput { input: 1 })
        ));
    }

    #[test]
    fn inactive_settings_are_ignored() {
        let recolouring = Recolouring::read(ByteView::new(&[0; 0x20]), 0);
        assert_eq!(recolouring.expect("complete settings"), None);
    }
}
