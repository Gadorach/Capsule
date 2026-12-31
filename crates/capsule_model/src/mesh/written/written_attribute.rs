use super::attribute_rows::AttributeRows;
use crate::hsd::ArchiveWriter;
use crate::mesh::attribute::{
    COLOUR_RGBA8, DESCRIPTION_ARRAY, DESCRIPTION_COUNT, DESCRIPTION_FORMAT, DESCRIPTION_KIND,
    DESCRIPTION_SIZE, DESCRIPTION_STORAGE, DESCRIPTION_STRIDE, KIND_COLOUR, KIND_COORDINATES, KIND_END,
    KIND_MATRIX, KIND_NORMAL, KIND_POSITION, NUMBER_F32, STORAGE_DIRECT, STORAGE_SHORT_INDEX,
};

const PLACE_STRIDE: u16 = 12;
const COORDINATES_STRIDE: u16 = 8;
const COLOUR_STRIDE: u16 = 4;

/// How the corners have an attribute.
#[derive(Debug, Clone, Copy)]
pub(super) struct WrittenAttribute {
    kind: u32,
    storage: u32,
    /// Whether they have every number of it.
    has_all: bool,
    format: u32,
    stride: u16,
    /// Where its rows are.
    rows: Option<usize>,
}

impl WrittenAttribute {
    /// The group of joints that moves a corner, which is written in the corner itself.
    pub(super) const MATRIX: Self = Self {
        kind: KIND_MATRIX,
        storage: STORAGE_DIRECT,
        has_all: false,
        format: 0,
        stride: 0,
        rows: None,
    };

    /// The positions, `rows` being none when forms give them.
    pub(super) const fn positions(rows: Option<usize>) -> Self {
        Self {
            kind: KIND_POSITION,
            storage: STORAGE_SHORT_INDEX,
            has_all: true,
            format: NUMBER_F32,
            stride: PLACE_STRIDE,
            rows,
        }
    }

    /// Writes the normals.
    pub(super) fn normals(writer: &mut ArchiveWriter, rows: &AttributeRows) -> Self {
        Self {
            kind: KIND_NORMAL,
            has_all: false,
            ..Self::positions(Some(rows.write(writer)))
        }
    }

    /// Writes the colours.
    pub(super) fn colours(writer: &mut ArchiveWriter, rows: &AttributeRows) -> Self {
        Self {
            kind: KIND_COLOUR,
            format: COLOUR_RGBA8,
            stride: COLOUR_STRIDE,
            ..Self::positions(Some(rows.write(writer)))
        }
    }

    /// Writes the places on the images.
    pub(super) fn coordinates(writer: &mut ArchiveWriter, rows: &AttributeRows) -> Self {
        Self {
            kind: KIND_COORDINATES,
            stride: COORDINATES_STRIDE,
            ..Self::positions(Some(rows.write(writer)))
        }
    }

    /// Writes what the corners of a polygon have, and tells where it is.
    pub(super) fn write_all(writer: &mut ArchiveWriter, attributes: &[Self]) -> usize {
        let list = writer.structure((attributes.len() + 1) * DESCRIPTION_SIZE);
        for (position, attribute) in attributes.iter().enumerate() {
            let entry = list + position * DESCRIPTION_SIZE;
            writer.set(entry + DESCRIPTION_KIND, attribute.kind.to_be_bytes());
            writer.set(entry + DESCRIPTION_STORAGE, attribute.storage.to_be_bytes());
            writer.set(
                entry + DESCRIPTION_COUNT,
                u32::from(attribute.has_all).to_be_bytes(),
            );
            writer.set(entry + DESCRIPTION_FORMAT, attribute.format.to_be_bytes());
            writer.set(entry + DESCRIPTION_STRIDE, attribute.stride.to_be_bytes());
            writer.point_to_any(entry + DESCRIPTION_ARRAY, attribute.rows);
        }
        let end = list + attributes.len() * DESCRIPTION_SIZE;
        writer.set(end + DESCRIPTION_KIND, KIND_END.to_be_bytes());
        list
    }
}
