use capsule_disc::bytes::OutOfBounds;
use glam::{Affine3A, Vec2, Vec3, Vec4};

use super::attribute::{Attribute, AttributeKind, AttributeValue};
use super::shape_set::ShapeSet;
use super::{FaceCulling, JOINTS_PER_VERTEX, Mesh, MeshShapes, Vertex};
use crate::DecodeError;
use crate::hsd::Archive;
use crate::material::MaterialDecoder;
use crate::skeleton::{JOINT_FLAGS, SkeletonDecoder};

pub(super) const JOINT_OBJECTS: usize = 0x10;
/// The joint holds particles or a path instead of a surface.
const JOINT_WITHOUT_SURFACE: u32 = 0x4020;

pub(super) const OBJECT_NEXT: usize = 0x04;
pub(super) const OBJECT_MATERIAL: usize = 0x08;
pub(super) const OBJECT_POLYGONS: usize = 0x0c;

pub(super) const POLYGON_NEXT: usize = 0x04;
pub(super) const POLYGON_ATTRIBUTES: usize = 0x08;
pub(super) const POLYGON_FLAGS: usize = 0x0c;
pub(super) const POLYGON_LIST_SIZE: usize = 0x0e;
pub(super) const POLYGON_LIST: usize = 0x10;
pub(super) const POLYGON_WEIGHTS: usize = 0x14;
pub(super) const POLYGON_SHAPES: usize = 0x14;
const POLYGON_KIND_MASK: u16 = 0x3000;
pub(super) const POLYGON_KIND_SHAPED: u16 = 0x1000;
pub(super) const POLYGON_KIND_WEIGHTED: u16 = 0x2000;
pub(super) const POLYGON_CULL_FRONT: u16 = 1 << 14;
pub(super) const POLYGON_CULL_BACK: u16 = 1 << 15;
pub(super) const LIST_BLOCK_SIZE: usize = 0x20;

const INSTRUCTION_END: u8 = 0;
const INSTRUCTION_MASK: u8 = 0xf8;
const INSTRUCTION_QUADS: u8 = 0x80;
pub(super) const INSTRUCTION_TRIANGLES: u8 = 0x90;
const INSTRUCTION_STRIP: u8 = 0x98;
const INSTRUCTION_FAN: u8 = 0xa0;

/// The console numbers its matrices three by three, one per row.
pub(super) const ROWS_PER_MATRIX: usize = 3;
pub(super) const INFLUENCE_SIZE: usize = 8;
pub(super) const INFLUENCE_WEIGHT: usize = 4;

/// Joints that move a vertex, with their share.
type Influences = Vec<(usize, f32)>;

/// A vertex as the drawing instructions give it.
struct Corner {
    /// The vertex, relative to its joint.
    vertex: Vertex,
    /// Group of joints that moves it.
    group: usize,
    /// Position in the forms of a surface that has some.
    shaped: usize,
}

/// Collects the triangles of every joint of a skeleton.
pub(crate) struct MeshDecoder<'a, 'b> {
    pub(crate) archive: &'a Archive<'a>,
    pub(crate) skeleton: &'b SkeletonDecoder<'a>,
    pub(crate) materials: &'b mut MaterialDecoder<'a>,
}

impl MeshDecoder<'_, '_> {
    /// Returns the meshes, each with its position in the file.
    pub(crate) fn decode(
        &mut self,
        includes: impl Fn(usize) -> bool,
    ) -> Result<Vec<(usize, Mesh)>, DecodeError> {
        let data = self.archive.data();
        let mut meshes = Vec::new();
        for (joint, &offset) in self.skeleton.order.iter().enumerate() {
            if !includes(self.skeleton.joints[joint].part) {
                continue;
            }
            if data.u32(offset + JOINT_FLAGS)? & JOINT_WITHOUT_SURFACE != 0 {
                continue;
            }
            let mut next_object = self.archive.pointer(offset + JOINT_OBJECTS);
            while let Some(object) = next_object {
                let material = self
                    .materials
                    .material(self.archive.pointer(object + OBJECT_MATERIAL))?;
                let mut next_polygon = self.archive.pointer(object + OBJECT_POLYGONS);
                while let Some(polygon) = next_polygon {
                    let mesh = self.decode_polygon(polygon, joint, material)?;
                    if !mesh.indices.is_empty() {
                        meshes.push((polygon, mesh));
                    }
                    next_polygon = self.archive.pointer(polygon + POLYGON_NEXT);
                }
                next_object = self.archive.pointer(object + OBJECT_NEXT);
            }
        }
        Ok(meshes)
    }

    fn decode_polygon(&self, polygon: usize, joint: usize, material: usize) -> Result<Mesh, DecodeError> {
        let data = self.archive.data();
        let field = |offset: usize, field: &'static str| {
            self.archive
                .pointer(polygon + offset)
                .ok_or(DecodeError::MissingField {
                    structure: "polygon",
                    offset: polygon,
                    field,
                })
        };
        let attributes = Attribute::read_all(self.archive, field(POLYGON_ATTRIBUTES, "attributes")?)?;
        let flags = data.u16(polygon + POLYGON_FLAGS)?;
        let (mut groups, mut shapes) = (Vec::new(), ShapeSet::default());
        match flags & POLYGON_KIND_MASK {
            POLYGON_KIND_WEIGHTED => groups = self.read_influences(polygon)?,
            POLYGON_KIND_SHAPED => {
                shapes = ShapeSet::read(self.archive, field(POLYGON_SHAPES, "forms")?)?;
            }
            _ => {}
        }
        let mut mesh = Mesh {
            part: self.skeleton.joints[joint].part,
            joint,
            material,
            culling: match (flags & POLYGON_CULL_FRONT != 0, flags & POLYGON_CULL_BACK != 0) {
                (true, false) => FaceCulling::Front,
                (false, true) => FaceCulling::Back,
                _ => FaceCulling::None,
            },
            vertices: Vec::new(),
            indices: Vec::new(),
            shapes: MeshShapes {
                forms: vec![Vec::new(); shapes.forms.len()],
            },
        };
        let mut cursor = field(POLYGON_LIST, "drawing instructions")?;
        let end = cursor + usize::from(data.u16(polygon + POLYGON_LIST_SIZE)?) * LIST_BLOCK_SIZE;
        while cursor < end {
            let offset = cursor;
            let instruction = data.u8(cursor)?;
            if instruction == INSTRUCTION_END {
                break;
            }
            let count = usize::from(data.u16(cursor + 1)?);
            cursor += size_of::<u8>() + size_of::<u16>();
            let first = mesh.vertices.len() as u32;
            for _ in 0..count {
                let corner = self.read_corner(&attributes, &shapes, &mut cursor)?;
                let group = groups.get(corner.group);
                mesh.vertices.push(self.place(corner.vertex, group, joint));
                for (form, places) in mesh.shapes.forms.iter_mut().zip(&shapes.forms) {
                    let position = places.get(corner.shaped).copied().unwrap_or_default();
                    let vertex = Vertex {
                        position,
                        ..corner.vertex
                    };
                    form.push(self.place(vertex, group, joint).position);
                }
            }
            let triangles = triangulate(instruction & INSTRUCTION_MASK, count as u32)
                .ok_or(DecodeError::UnknownInstruction { instruction, offset })?;
            mesh.indices
                .extend(triangles.into_iter().map(|corner| first + corner));
        }
        Ok(mesh)
    }

    fn read_corner(
        &self,
        attributes: &[Attribute],
        shapes: &ShapeSet,
        cursor: &mut usize,
    ) -> Result<Corner, OutOfBounds> {
        let data = self.archive.data();
        let mut vertex = Vertex {
            position: Vec3::ZERO,
            normal: Vec3::Y,
            coordinates: Vec2::ZERO,
            colour: Vec4::ONE,
            joints: [0; JOINTS_PER_VERTEX],
            weights: [0.0; JOINTS_PER_VERTEX],
        };
        let (mut group, mut shaped) = (0, 0);
        for attribute in attributes {
            if let (AttributeKind::Position, Some(first_form)) = (attribute.kind, shapes.forms.first()) {
                shaped = attribute.read_index(data, cursor)?;
                vertex.position = first_form.get(shaped).copied().unwrap_or_default();
                continue;
            }
            match (attribute.kind, attribute.read(data, cursor)?) {
                (AttributeKind::Matrix, Some(AttributeValue::Matrix(row))) => {
                    group = usize::from(row) / ROWS_PER_MATRIX;
                }
                (AttributeKind::Position, Some(AttributeValue::Numbers(numbers))) => {
                    vertex.position = numbers.into();
                }
                (AttributeKind::Normal, Some(AttributeValue::Numbers(numbers))) => {
                    vertex.normal = numbers.into();
                }
                (AttributeKind::Coordinates, Some(AttributeValue::Numbers([u, v, _]))) => {
                    vertex.coordinates = Vec2::new(u, v);
                }
                (AttributeKind::Colour, Some(AttributeValue::Colour(colour))) => vertex.colour = colour,
                _ => {}
            }
        }
        Ok(Corner {
            vertex,
            group,
            shaped,
        })
    }

    /// Moves a vertex to its place in the model at rest and assigns it to its joints.
    ///
    /// A vertex moved by several joints is already stored in place.
    fn place(&self, mut vertex: Vertex, group: Option<&Influences>, joint: usize) -> Vertex {
        let own_joint = [(joint, 1.0)];
        let influences = group
            .filter(|group| !group.is_empty())
            .map_or(own_joint.as_slice(), Vec::as_slice);
        let placement = match influences {
            [(joint, _)] => self.skeleton.bind[*joint],
            _ => Affine3A::IDENTITY,
        };
        vertex.position = placement.transform_point3(vertex.position);
        vertex.normal = placement.transform_vector3(vertex.normal).normalize_or(Vec3::Y);
        let total: f32 = influences
            .iter()
            .take(JOINTS_PER_VERTEX)
            .map(|(_, weight)| weight)
            .sum();
        for (slot, &(joint, weight)) in influences.iter().take(JOINTS_PER_VERTEX).enumerate() {
            vertex.joints[slot] = joint as u16;
            vertex.weights[slot] = if total > 0.0 { weight / total } else { 0.0 };
        }
        vertex
    }

    fn read_influences(&self, polygon: usize) -> Result<Vec<Influences>, OutOfBounds> {
        let Some(groups) = self.archive.pointer(polygon + POLYGON_WEIGHTS) else {
            return Ok(Vec::new());
        };
        self.archive
            .pointer_array(groups)
            .map(|group| {
                (0..)
                    .map(|index| group + index * INFLUENCE_SIZE)
                    .map_while(|entry| Some((entry, self.archive.pointer(entry)?)))
                    .filter_map(|(entry, joint)| Some((entry, self.skeleton.position(joint)?)))
                    .map(|(entry, joint)| Ok((joint, self.archive.data().f32(entry + INFLUENCE_WEIGHT)?)))
                    .collect()
            })
            .collect()
    }
}

fn triangulate(instruction: u8, count: u32) -> Option<Vec<u32>> {
    let triangles: Vec<[u32; 3]> = match instruction {
        INSTRUCTION_TRIANGLES => (0..count / 3)
            .map(|index| index * 3)
            .map(|i| [i, i + 1, i + 2])
            .collect(),
        INSTRUCTION_QUADS => (0..count / 4)
            .map(|index| index * 4)
            .flat_map(|i| [[i, i + 1, i + 2], [i, i + 2, i + 3]])
            .collect(),
        // Every other triangle of a strip is stored turned over.
        INSTRUCTION_STRIP => (0..count.saturating_sub(2))
            .map(|i| {
                if i.is_multiple_of(2) {
                    [i, i + 1, i + 2]
                } else {
                    [i + 1, i, i + 2]
                }
            })
            .collect(),
        INSTRUCTION_FAN => (1..count.saturating_sub(1)).map(|i| [0, i, i + 1]).collect(),
        _ => return None,
    };
    Some(triangles.into_iter().flatten().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_instruction_becomes_triangles() {
        assert_eq!(triangulate(INSTRUCTION_TRIANGLES, 3), Some(vec![0, 1, 2]));
        assert_eq!(triangulate(INSTRUCTION_QUADS, 4), Some(vec![0, 1, 2, 0, 2, 3]));
        assert_eq!(triangulate(INSTRUCTION_STRIP, 4), Some(vec![0, 1, 2, 2, 1, 3]));
        assert_eq!(triangulate(INSTRUCTION_FAN, 4), Some(vec![0, 1, 2, 0, 2, 3]));
        assert_eq!(triangulate(INSTRUCTION_STRIP, 0), Some(vec![]));
        assert_eq!(triangulate(0x88, 3), None);
    }
}
