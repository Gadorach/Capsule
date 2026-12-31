use capsule_disc::bytes::OutOfBounds;
use glam::Vec3;

use super::attribute::{Attribute, AttributeKind, AttributeValue};
use crate::hsd::Archive;

pub(super) const SET_COUNT: usize = 0x02;
pub(super) const SET_CORNER_COUNT: usize = 0x04;
pub(super) const SET_ATTRIBUTES: usize = 0x08;
pub(super) const SET_LISTS: usize = 0x0c;

/// The forms a surface takes one after the other.
///
/// The drawing instructions of such a surface give the position of a corner in these lists.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct ShapeSet {
    /// For each form, the place of each corner.
    pub(super) forms: Vec<Vec<Vec3>>,
}

impl ShapeSet {
    /// Reads the forms described at `offset`.
    pub(super) fn read(archive: &Archive, offset: usize) -> Result<Self, OutOfBounds> {
        let data = archive.data();
        let (Some(attributes), Some(lists)) = (
            archive.pointer(offset + SET_ATTRIBUTES),
            archive.pointer(offset + SET_LISTS),
        ) else {
            return Ok(Self::default());
        };
        let attributes = Attribute::read_all(archive, attributes)?;
        let Some(attribute) = attributes
            .iter()
            .find(|attribute| attribute.kind == AttributeKind::Position)
        else {
            return Ok(Self::default());
        };
        let corner_count = data.u32(offset + SET_CORNER_COUNT)?;
        // The last form is written once more after the others.
        let form_count = usize::from(data.u16(offset + SET_COUNT)?) + 1;
        let forms = archive.pointer_array(lists).take(form_count).map(|mut cursor| {
            let places = (0..corner_count).map(|_| match attribute.read(data, &mut cursor)? {
                Some(AttributeValue::Numbers(numbers)) => Ok(numbers.into()),
                _ => Ok(Vec3::ZERO),
            });
            places.collect()
        });
        Ok(Self {
            forms: forms.collect::<Result<_, _>>()?,
        })
    }
}
