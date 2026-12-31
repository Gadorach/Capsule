use glam::{Affine3A, Vec4};

use super::attribute_rows::AttributeRows;
use super::written_attribute::WrittenAttribute;
use crate::hsd::ArchiveWriter;
use crate::mesh::{Mesh, Vertex};

/// What the corners of a polygon have, each one naming the rows of what it has.
#[derive(Debug, Default)]
pub(super) struct CornerRows {
    /// Whether forms give the places of the corners.
    pub(super) has_forms: bool,
    /// Whether the corners have colours.
    has_colours: bool,
    positions: AttributeRows,
    normals: AttributeRows,
    colours: AttributeRows,
    coordinates: AttributeRows,
    /// How many corners there are.
    count: u16,
}

impl CornerRows {
    pub(super) fn new(mesh: &Mesh, has_forms: bool) -> Self {
        Self {
            has_forms,
            has_colours: mesh.vertices.iter().any(|vertex| vertex.colour != Vec4::ONE),
            ..Self::default()
        }
    }

    /// Adds a corner, `placement` taking it to where the file has it, and tells what the list has for it.
    pub(super) fn add(&mut self, vertex: &Vertex, placement: &Affine3A) -> Vec<u8> {
        let position = if self.has_forms {
            // The corners are numbered, and the forms give their places in this order.
            self.count
        } else {
            let place = placement.transform_point3(vertex.position);
            self.positions.numbers(&place.to_array())
        };
        self.count += 1;
        let normal = placement.transform_vector3(vertex.normal).normalize_or_zero();
        let mut rows = vec![position, self.normals.numbers(&normal.to_array())];
        if self.has_colours {
            rows.push(self.colours.place(&vertex.colour.to_array().map(byte)));
        }
        rows.push(self.coordinates.numbers(&vertex.coordinates.to_array()));
        rows.into_iter().flat_map(u16::to_be_bytes).collect()
    }

    /// Writes the rows, and describes them in the order in which the corners name them.
    pub(super) fn write(&self, writer: &mut ArchiveWriter) -> Vec<WrittenAttribute> {
        let places = (!self.has_forms).then(|| self.positions.write(writer));
        let mut attributes = vec![
            WrittenAttribute::positions(places),
            WrittenAttribute::normals(writer, &self.normals),
        ];
        if self.has_colours {
            attributes.push(WrittenAttribute::colours(writer, &self.colours));
        }
        attributes.push(WrittenAttribute::coordinates(writer, &self.coordinates));
        attributes
    }
}

fn byte(channel: f32) -> u8 {
    (channel.clamp(0.0, 1.0) * f32::from(u8::MAX)).round() as u8
}
