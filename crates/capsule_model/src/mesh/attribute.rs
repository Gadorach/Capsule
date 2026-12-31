use capsule_disc::bytes::{ByteView, OutOfBounds};
use glam::Vec4;

use crate::hsd::Archive;
use crate::texture::pixel;

pub(super) const DESCRIPTION_SIZE: usize = 0x18;
pub(super) const DESCRIPTION_KIND: usize = 0x00;
pub(super) const DESCRIPTION_STORAGE: usize = 0x04;
pub(super) const DESCRIPTION_COUNT: usize = 0x08;
pub(super) const DESCRIPTION_FORMAT: usize = 0x0c;
const DESCRIPTION_FRACTION: usize = 0x10;
pub(super) const DESCRIPTION_STRIDE: usize = 0x12;
pub(super) const DESCRIPTION_ARRAY: usize = 0x14;
pub(super) const KIND_END: u32 = 0xff;

pub(super) const KIND_MATRIX: u32 = 0;
const KIND_LAST_MATRIX: u32 = 8;
pub(super) const KIND_POSITION: u32 = 9;
pub(super) const KIND_NORMAL: u32 = 10;
pub(super) const KIND_COLOUR: u32 = 11;
const KIND_SECOND_COLOUR: u32 = 12;
pub(super) const KIND_COORDINATES: u32 = 13;

pub(super) const STORAGE_DIRECT: u32 = 1;
const STORAGE_BYTE_INDEX: u32 = 2;
pub(super) const STORAGE_SHORT_INDEX: u32 = 3;

const NUMBER_U8: u32 = 0;
const NUMBER_I8: u32 = 1;
const NUMBER_U16: u32 = 2;
const NUMBER_I16: u32 = 3;
pub(super) const NUMBER_F32: u32 = 4;

const COLOUR_RGB565: u32 = 0;
const COLOUR_RGB8: u32 = 1;
const COLOUR_RGBX8: u32 = 2;
const COLOUR_RGBA4: u32 = 3;
const COLOUR_RGBA6: u32 = 4;
pub(super) const COLOUR_RGBA8: u32 = 5;

/// What a vertex attribute describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AttributeKind {
    Matrix,
    Position,
    Normal,
    Colour,
    Coordinates,
    Unused,
}

/// Value read for one attribute.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum AttributeValue {
    Matrix(u8),
    Numbers([f32; 3]),
    Colour(Vec4),
}

/// How one attribute is stored for every vertex of a mesh.
#[derive(Debug, Clone, Copy)]
pub(super) struct Attribute {
    pub(super) kind: AttributeKind,
    storage: u32,
    is_matrix: bool,
    is_colour: bool,
    component_count: usize,
    format: u32,
    fraction: u8,
    stride: usize,
    array: Option<usize>,
}

impl Attribute {
    /// Reads the list of attributes at `offset`.
    pub(super) fn read_all(archive: &Archive, offset: usize) -> Result<Vec<Self>, OutOfBounds> {
        let data = archive.data();
        let mut attributes = Vec::new();
        let mut entry = offset;
        loop {
            let kind = data.u32(entry + DESCRIPTION_KIND)?;
            if kind == KIND_END {
                return Ok(attributes);
            }
            let has_all_components = data.u32(entry + DESCRIPTION_COUNT)? != 0;
            attributes.push(Self {
                kind: match kind {
                    KIND_MATRIX => AttributeKind::Matrix,
                    KIND_POSITION => AttributeKind::Position,
                    KIND_NORMAL => AttributeKind::Normal,
                    KIND_COLOUR => AttributeKind::Colour,
                    KIND_COORDINATES => AttributeKind::Coordinates,
                    _ => AttributeKind::Unused,
                },
                storage: data.u32(entry + DESCRIPTION_STORAGE)?,
                is_matrix: kind <= KIND_LAST_MATRIX,
                is_colour: matches!(kind, KIND_COLOUR | KIND_SECOND_COLOUR),
                component_count: match (kind, has_all_components) {
                    (KIND_POSITION, false) => 2,
                    (KIND_POSITION | KIND_NORMAL, _) => 3,
                    (_, false) => 1,
                    _ => 2,
                },
                format: data.u32(entry + DESCRIPTION_FORMAT)?,
                fraction: data.u8(entry + DESCRIPTION_FRACTION)?,
                stride: data.u16(entry + DESCRIPTION_STRIDE)?.into(),
                array: archive.pointer(entry + DESCRIPTION_ARRAY),
            });
            entry += DESCRIPTION_SIZE;
        }
    }

    /// Reads the position in a list that the vertex at `cursor` has instead of a value, and moves past it.
    pub(super) fn read_index(&self, data: ByteView, cursor: &mut usize) -> Result<usize, OutOfBounds> {
        let start = *cursor;
        if self.storage == STORAGE_BYTE_INDEX {
            *cursor += size_of::<u8>();
            data.u8(start).map(usize::from)
        } else {
            *cursor += size_of::<u16>();
            data.u16(start).map(usize::from)
        }
    }

    /// Reads the attribute for the vertex at `cursor`, which moves past it.
    pub(super) fn read(
        &self,
        data: ByteView,
        cursor: &mut usize,
    ) -> Result<Option<AttributeValue>, OutOfBounds> {
        let source = match self.storage {
            STORAGE_DIRECT => {
                let start = *cursor;
                *cursor += self.stored_size();
                Some(start)
            }
            STORAGE_BYTE_INDEX | STORAGE_SHORT_INDEX => {
                let index = self.read_index(data, cursor)?;
                self.array.map(|array| array + index * self.stride)
            }
            _ => None,
        };
        let Some(source) = source.filter(|_| self.kind != AttributeKind::Unused) else {
            return Ok(None);
        };
        Ok(Some(if self.is_matrix {
            AttributeValue::Matrix(data.u8(source)?)
        } else if self.is_colour {
            AttributeValue::Colour(read_colour(data, source, self.format)?)
        } else {
            AttributeValue::Numbers(self.read_numbers(data, source)?)
        }))
    }

    fn stored_size(&self) -> usize {
        if self.is_matrix {
            size_of::<u8>()
        } else if self.is_colour {
            match self.format {
                COLOUR_RGB565 | COLOUR_RGBA4 => 2,
                COLOUR_RGB8 | COLOUR_RGBA6 => 3,
                _ => 4,
            }
        } else {
            self.component_count * self.number_size()
        }
    }

    const fn number_size(&self) -> usize {
        match self.format {
            NUMBER_U8 | NUMBER_I8 => size_of::<u8>(),
            NUMBER_U16 | NUMBER_I16 => size_of::<u16>(),
            _ => size_of::<f32>(),
        }
    }

    /// Whole numbers are fractions with `fraction` binary digits after the point.
    fn read_numbers(&self, data: ByteView, source: usize) -> Result<[f32; 3], OutOfBounds> {
        let scale = libm::exp2f(-f32::from(self.fraction));
        let mut numbers = [0.0; 3];
        for (index, number) in numbers.iter_mut().take(self.component_count).enumerate() {
            let offset = source + index * self.number_size();
            *number = match self.format {
                NUMBER_U8 => f32::from(data.u8(offset)?) * scale,
                NUMBER_I8 => f32::from(data.i8(offset)?) * scale,
                NUMBER_U16 => f32::from(data.u16(offset)?) * scale,
                NUMBER_I16 => f32::from(data.i16(offset)?) * scale,
                _ => data.f32(offset)?,
            };
        }
        Ok(numbers)
    }
}

fn read_colour(data: ByteView, offset: usize, format: u32) -> Result<Vec4, OutOfBounds> {
    let bytes = match format {
        COLOUR_RGB565 => pixel::rgb565(data.u16(offset)?),
        COLOUR_RGB8 | COLOUR_RGBX8 => [
            data.u8(offset)?,
            data.u8(offset + 1)?,
            data.u8(offset + 2)?,
            u8::MAX,
        ],
        COLOUR_RGBA4 => pixel::rgba4(data.u16(offset)?),
        COLOUR_RGBA6 => pixel::rgba6([data.u8(offset)?, data.u8(offset + 1)?, data.u8(offset + 2)?]),
        _ => data.u32(offset)?.to_be_bytes(),
    };
    Ok(Vec4::from_array(
        bytes.map(|channel| f32::from(channel) / f32::from(u8::MAX)),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_colours_are_unpacked() {
        let six_bits = [0b1111_1100, 0b0000_1111, 0b1100_0000];
        assert_eq!(
            read_colour(ByteView::new(&six_bits), 0, COLOUR_RGBA6),
            Ok(Vec4::new(1.0, 0.0, 1.0, 0.0))
        );
        assert_eq!(
            read_colour(ByteView::new(&[0xf0, 0x0f]), 0, COLOUR_RGBA4),
            Ok(Vec4::new(1.0, 0.0, 0.0, 1.0))
        );
    }
}
