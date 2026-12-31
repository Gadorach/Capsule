use capsule_disc::bytes::{ByteView, OutOfBounds};

use super::{Interpolation, Keyframe, Track};
use crate::DecodeError;
use crate::hsd::Archive;

pub(super) const ANIMATION_LENGTH: usize = 0x04;
pub(super) const ANIMATION_TRACKS: usize = 0x08;
pub(super) const TRACK_NEXT: usize = 0x00;
pub(super) const TRACK_SIZE: usize = 0x04;
/// Position in the keys of the first frame of the animation.
pub(super) const TRACK_START: usize = 0x08;
pub(super) const TRACK_CHANNEL: usize = 0x0c;
const TRACK_VALUE_FORMAT: usize = 0x0d;
const TRACK_SLOPE_FORMAT: usize = 0x0e;
pub(super) const TRACK_KEYS: usize = 0x10;

const OPERATION_MASK: u8 = 0x0f;
pub(super) const OPERATION_HOLD: u8 = 1;
pub(super) const OPERATION_LINEAR: u8 = 2;
const OPERATION_FLAT_CURVE: u8 = 3;
pub(super) const OPERATION_CURVE: u8 = 4;
pub(super) const OPERATION_SLOPE: u8 = 5;
const OPERATION_KEY: u8 = 6;
const COUNT_SHIFT: u8 = 4;
const COUNT_MASK: u8 = 0x7;
const COUNT_BITS: u32 = 3;
pub(super) const CONTINUES: u8 = 0x80;
pub(super) const PACKED_BITS: u32 = 7;

const NUMBER_KIND_MASK: u8 = 0xe0;
const NUMBER_FRACTION_MASK: u8 = 0x1f;
const NUMBER_FLOAT: u8 = 0x00;
const NUMBER_I16: u8 = 0x20;
const NUMBER_U16: u8 = 0x40;
const NUMBER_I8: u8 = 0x60;

/// Length of the animation stored at `offset`, in frames.
pub(crate) fn animation_length(archive: &Archive, offset: usize) -> Result<f32, OutOfBounds> {
    archive.data().f32(offset + ANIMATION_LENGTH)
}

/// Decodes the tracks of the animation stored at `offset`, each with the number of what it changes.
pub(crate) fn decode_tracks(archive: &Archive, offset: usize) -> Result<Vec<(u8, Track)>, DecodeError> {
    let mut tracks = Vec::new();
    let mut next = archive.pointer(offset + ANIMATION_TRACKS);
    while let Some(track) = next {
        let channel = archive.data().u8(track + TRACK_CHANNEL)?;
        tracks.push((channel, decode_track(archive, track)?));
        next = archive.pointer(track + TRACK_NEXT);
    }
    Ok(tracks)
}

struct KeyReader<'a> {
    data: ByteView<'a>,
    offset: usize,
}

impl KeyReader<'_> {
    fn byte(&mut self) -> Result<u8, OutOfBounds> {
        let byte = self.data.u8(self.offset)?;
        self.offset += 1;
        Ok(byte)
    }

    fn little_endian<const LENGTH: usize>(&mut self) -> Result<[u8; LENGTH], OutOfBounds> {
        let mut bytes = [0; LENGTH];
        bytes.copy_from_slice(self.data.slice(self.offset, LENGTH)?);
        self.offset += LENGTH;
        Ok(bytes)
    }

    /// Reads a number split in groups of seven bits, lowest first, added to `start` above `shift` bits.
    fn packed(&mut self, start: u32, mut shift: u32) -> Result<u32, OutOfBounds> {
        let mut value = start;
        loop {
            let byte = self.byte()?;
            let part = u32::from(byte & !CONTINUES).checked_shl(shift).unwrap_or(0);
            value = value.wrapping_add(part);
            shift += PACKED_BITS;
            if byte & CONTINUES == 0 {
                return Ok(value);
            }
        }
    }

    /// Reads a number stored as a float or as a fraction whose size is part of the format.
    fn number(&mut self, format: u8) -> Result<f32, OutOfBounds> {
        let whole = match format & NUMBER_KIND_MASK {
            NUMBER_FLOAT => return Ok(f32::from_le_bytes(self.little_endian()?)),
            NUMBER_I16 => f32::from(i16::from_le_bytes(self.little_endian()?)),
            NUMBER_U16 => f32::from(u16::from_le_bytes(self.little_endian()?)),
            NUMBER_I8 => f32::from(i8::from_le_bytes(self.little_endian()?)),
            _ => f32::from(self.byte()?),
        };
        Ok(whole / (1_u32 << (format & NUMBER_FRACTION_MASK)) as f32)
    }
}

fn decode_track(archive: &Archive, offset: usize) -> Result<Track, DecodeError> {
    let data = archive.data();
    let Some(keys) = archive.pointer(offset + TRACK_KEYS) else {
        return Ok(Track::default());
    };
    let size = data.size(offset + TRACK_SIZE)?;
    let stream = ByteView::new(data.slice(keys, size)?);
    let value_format = data.u8(offset + TRACK_VALUE_FORMAT)?;
    let slope_format = data.u8(offset + TRACK_SLOPE_FORMAT)?;
    // The start is a whole number kept as a float.
    let start = data.f32(offset + TRACK_START)?.trunc();
    let mut keys = decode_keys(stream, value_format, slope_format)?;
    for key in &mut keys {
        key.frame -= start;
    }
    Ok(Track { keys })
}

fn decode_keys(stream: ByteView, value_format: u8, slope_format: u8) -> Result<Vec<Keyframe>, OutOfBounds> {
    let mut reader = KeyReader {
        data: stream,
        offset: 0,
    };
    let mut keys: Vec<Keyframe> = Vec::new();
    let mut frame = 0;
    while reader.offset < stream.len() {
        let head = reader.byte()?;
        let operation = head & OPERATION_MASK;
        let mut count = u32::from((head >> COUNT_SHIFT) & COUNT_MASK) + 1;
        if head & CONTINUES != 0 {
            count = reader.packed(count, COUNT_BITS)?;
        }
        for _ in 0..count {
            if reader.offset >= stream.len() {
                break;
            }
            if operation == OPERATION_SLOPE {
                // A lone slope breaks the curve: it replaces how the previous key is left.
                let slope = reader.number(slope_format)?;
                if let Some(key) = keys.last_mut() {
                    key.leaving = slope;
                }
                continue;
            }
            let interpolation = match operation {
                OPERATION_HOLD | OPERATION_KEY => Interpolation::Hold,
                OPERATION_LINEAR => Interpolation::Linear,
                OPERATION_FLAT_CURVE | OPERATION_CURVE => Interpolation::Curve,
                _ => return Ok(keys),
            };
            let value = reader.number(value_format)?;
            let slope = if operation == OPERATION_CURVE {
                reader.number(slope_format)?
            } else {
                0.0
            };
            keys.push(Keyframe {
                frame: frame as f32,
                value,
                arriving: slope,
                leaving: slope,
                interpolation,
            });
            if reader.offset < stream.len() {
                frame += reader.packed(0, 0)?;
            }
        }
    }
    Ok(keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unpacked() {
        let two_curves = OPERATION_CURVE | (1 << COUNT_SHIFT);
        let stream = [
            two_curves,
            4,
            2,
            10,
            8,
            0,
            5,
            OPERATION_SLOPE,
            6,
            OPERATION_HOLD,
            1,
            0,
        ];
        let unsigned_quarter = 0x80 | 2;
        let keys = decode_keys(ByteView::new(&stream), unsigned_quarter, 0x80).expect("valid keys");
        let summary: Vec<_> = keys
            .iter()
            .map(|key| (key.frame, key.value, key.arriving, key.leaving))
            .collect();
        assert_eq!(
            summary,
            [
                (0.0, 1.0, 2.0, 2.0),
                (10.0, 2.0, 0.0, 6.0),
                (15.0, 0.25, 0.0, 0.0)
            ]
        );
        assert_eq!(keys[2].interpolation, Interpolation::Hold);
    }

    #[test]
    fn a_truncated_key_is_an_error() {
        assert!(decode_keys(ByteView::new(&[OPERATION_CURVE, 1]), 0, 0).is_err());
    }
}
