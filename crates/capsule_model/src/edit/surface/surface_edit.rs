use std::collections::{BTreeMap, BTreeSet};

use glam::Vec3;
use serde::{Deserialize, Serialize};

use super::{AddedVertex, SourceVertex, SurfaceEditError, SurfaceSource, VertexShift};
use crate::mesh::{CORNERS_PER_TRIANGLE, JOINTS_PER_VERTEX, Mesh, MeshShapes, Vertex};
use crate::polygon::{Polygon, face_triangles};

/// Least share a joint keeps of a vertex.
const LEAST_WEIGHT: f32 = 1.0e-4;

/// What has been changed in a surface.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SurfaceEdit {
    /// What is added to the vertices of the file that have changed, by their positions.
    pub moved: BTreeMap<u32, VertexShift>,
    /// The triangles of the file that are taken away, by their positions.
    pub removed: BTreeSet<u32>,
    /// The vertices that are added, which come after those of the file.
    pub added: Vec<AddedVertex>,
    /// The faces that are added, by the positions of their corners.
    pub faces: Vec<Vec<u32>>,
}

impl SurfaceEdit {
    /// Whether it changes nothing.
    #[must_use]
    pub fn is_none(&self) -> bool {
        self.moved.is_empty() && self.removed.is_empty() && self.faces.is_empty()
    }

    /// Every vertex of the surface once it is changed, those of the file first, whether a triangle uses it or not.
    ///
    /// # Errors
    /// Fails when a vertex it changes does not exist.
    pub fn vertices(&self, source: &SurfaceSource) -> Result<Vec<Vertex>, SurfaceEditError> {
        let mut vertices = source.mesh.vertices.clone();
        for (vertex, shift) in &self.moved {
            let moved = vertices.get_mut(*vertex as usize);
            let moved = moved.ok_or(SurfaceEditError::MissingVertex { vertex: *vertex })?;
            *moved = shifted(&[(moved, 1.0)], shift, source.first_joint);
        }
        for added in &self.added {
            let sources = added.sources.iter().map(|(vertex, share)| {
                let found = of_file(*vertex, source.meshes, |mesh| {
                    mesh.vertices.get(vertex.vertex as usize)
                })?;
                Ok((found, *share))
            });
            let sources = sources.collect::<Result<Vec<_>, _>>()?;
            vertices.push(shifted(&sources, &added.shift, source.first_joint));
        }
        Ok(vertices)
    }

    /// The surface once it is changed, without the vertices that no triangle uses.
    ///
    /// # Errors
    /// Fails when a vertex or a triangle it changes does not exist.
    pub fn apply(&self, source: &SurfaceSource) -> Result<Mesh, SurfaceEditError> {
        let vertices = self.vertices(source)?;
        let mut indices = self
            .kept(source.mesh)?
            .map(|(_, corners)| corners)
            .collect::<Vec<_>>()
            .concat();
        for face in &self.faces {
            let places = face.iter().map(|corner| {
                let vertex = vertices.get(*corner as usize);
                vertex
                    .map(|vertex| vertex.position)
                    .ok_or(SurfaceEditError::MissingCorner { corner: *corner })
            });
            let polygon = Polygon {
                places: places.collect::<Result<_, _>>()?,
            };
            let triangles = face_triangles(&polygon).into_iter().flatten();
            indices.extend(triangles.map(|corner| face[corner]));
        }
        let forms = self.forms(source, &vertices)?;
        Ok(compact(Mesh {
            vertices,
            indices,
            shapes: MeshShapes { forms },
            ..source.mesh.clone()
        }))
    }

    /// The triangles of the file that stay, with their positions.
    ///
    /// # Errors
    /// Fails when a triangle that is taken away does not exist.
    pub fn kept<'a>(
        &'a self,
        mesh: &'a Mesh,
    ) -> Result<impl Iterator<Item = (u32, [u32; CORNERS_PER_TRIANGLE])>, SurfaceEditError> {
        let (triangles, _) = mesh.indices.as_chunks::<CORNERS_PER_TRIANGLE>();
        match self.removed.last() {
            Some(triangle) if *triangle as usize >= triangles.len() => {
                Err(SurfaceEditError::MissingTriangle { triangle: *triangle })
            }
            _ => Ok((0..)
                .zip(triangles.iter().copied())
                .filter(|(triangle, _)| !self.removed.contains(triangle))),
        }
    }

    /// The forms of the surface once it is changed, each vertex moving as those it comes from.
    fn forms(&self, source: &SurfaceSource, vertices: &[Vertex]) -> Result<Vec<Vec<Vec3>>, SurfaceEditError> {
        let count = source.mesh.shapes.forms.len();
        let kept = source.mesh.vertices.len();
        let form = |form: usize| {
            let own = &source.mesh.shapes.forms[form];
            let moved = (0..).zip(own).map(|(vertex, place)| {
                let shift = self.moved.get(&vertex);
                Ok(*place + shift.map_or(Vec3::ZERO, |shift| shift.position))
            });
            let added = self
                .added
                .iter()
                .zip(vertices.iter().skip(kept))
                .map(|(added, vertex)| {
                    if added.sources.is_empty() {
                        return Ok(vertex.position);
                    }
                    let places = added.sources.iter().map(|(vertex, share)| {
                        let position = vertex.vertex as usize;
                        let place = of_file(*vertex, source.meshes, |mesh| {
                            let still = || mesh.vertices.get(position).map(|vertex| &vertex.position);
                            mesh.shapes
                                .forms
                                .get(form)
                                .map_or_else(still, |form| form.get(position))
                        })?;
                        Ok(*place * *share)
                    });
                    Ok(places.sum::<Result<Vec3, _>>()? + added.shift.position)
                });
            moved.chain(added).collect()
        };
        (0..count).map(form).collect()
    }
}

/// What a surface of the file has for a vertex.
fn of_file<'a, T>(
    vertex: SourceVertex,
    meshes: &'a [Mesh],
    find: impl FnOnce(&'a Mesh) -> Option<&'a T>,
) -> Result<&'a T, SurfaceEditError> {
    let SourceVertex { surface, vertex } = vertex;
    let mesh = meshes.get(surface as usize);
    mesh.and_then(find)
        .ok_or(SurfaceEditError::MissingSource { surface, vertex })
}

/// The vertex between others, given their shares, once something is added to it.
fn shifted(sources: &[(&Vertex, f32)], shift: &VertexShift, first_joint: usize) -> Vertex {
    let mut joints: BTreeMap<u16, f32> = BTreeMap::new();
    let mut vertex = Vertex {
        position: shift.position,
        normal: shift.normal,
        coordinates: shift.coordinates,
        colour: shift.colour,
        joints: [0; JOINTS_PER_VERTEX],
        weights: [0.0; JOINTS_PER_VERTEX],
    };
    for (source, share) in sources {
        vertex.position += source.position * *share;
        vertex.normal += source.normal * *share;
        vertex.coordinates += source.coordinates * *share;
        vertex.colour += source.colour * *share;
        for (joint, weight) in source.joints.into_iter().zip(source.weights) {
            if weight > 0.0 {
                *joints.entry(joint).or_default() += weight * share;
            }
        }
    }
    if let ([(source, _)], true) = (sources, shift.weights.is_empty()) {
        (vertex.joints, vertex.weights) = (source.joints, source.weights);
        return vertex;
    }
    for (joint, weight) in &shift.weights {
        let joint = first_joint + usize::from(*joint);
        *joints
            .entry(u16::try_from(joint).unwrap_or(u16::MAX))
            .or_default() += weight;
    }
    let mut joints: Vec<_> = joints
        .into_iter()
        .filter(|(_, weight)| *weight >= LEAST_WEIGHT)
        .collect();
    joints.sort_by(|(first, larger), (second, weight)| weight.total_cmp(larger).then(first.cmp(second)));
    joints.truncate(JOINTS_PER_VERTEX);
    let whole: f32 = joints.iter().map(|(_, weight)| weight).sum();
    if let Some((first, _)) = joints.first() {
        vertex.joints = [*first; JOINTS_PER_VERTEX];
    }
    for (slot, (joint, weight)) in joints.into_iter().enumerate() {
        vertex.joints[slot] = joint;
        vertex.weights[slot] = weight / whole;
    }
    vertex
}

/// The surface without the vertices that no triangle uses.
fn compact(mesh: Mesh) -> Mesh {
    let used: BTreeSet<u32> = mesh.indices.iter().copied().collect();
    if used.len() == mesh.vertices.len() {
        return mesh;
    }
    let places: BTreeMap<u32, u32> = used.iter().copied().zip(0..).collect();
    let kept = |form: &Vec<Vec3>| {
        used.iter()
            .filter_map(|vertex| form.get(*vertex as usize))
            .copied()
            .collect()
    };
    Mesh {
        vertices: used
            .iter()
            .filter_map(|vertex| mesh.vertices.get(*vertex as usize))
            .copied()
            .collect(),
        indices: mesh.indices.iter().map(|corner| places[corner]).collect(),
        shapes: MeshShapes {
            forms: mesh.shapes.forms.iter().map(kept).collect(),
        },
        ..mesh
    }
}

#[cfg(test)]
mod tests {
    use glam::{Vec2, Vec4};

    use super::*;
    use crate::mesh::FaceCulling;

    fn vertex(position: Vec3, joint: u16) -> Vertex {
        Vertex {
            position,
            normal: Vec3::Z,
            coordinates: position.truncate(),
            colour: Vec4::ONE,
            joints: [joint; JOINTS_PER_VERTEX],
            weights: [1.0, 0.0, 0.0, 0.0],
        }
    }

    /// A square made of two triangles, carried by the joint 5.
    fn square() -> Mesh {
        Mesh {
            part: 0,
            joint: 5,
            material: 0,
            culling: FaceCulling::Back,
            vertices: [Vec3::ZERO, Vec3::Y, Vec3::new(1.0, 1.0, 0.0), Vec3::X]
                .map(|place| vertex(place, 5))
                .into(),
            indices: vec![0, 1, 2, 0, 2, 3],
            shapes: MeshShapes::default(),
        }
    }

    fn apply(edit: &SurfaceEdit, mesh: &Mesh) -> Result<Mesh, SurfaceEditError> {
        edit.apply(&SurfaceSource {
            mesh,
            meshes: std::slice::from_ref(mesh),
            first_joint: 4,
        })
    }

    const fn source(vertex: u32) -> SourceVertex {
        SourceVertex { surface: 0, vertex }
    }

    #[test]
    fn a_surface_without_any_change_stays_the_same() {
        assert_eq!(apply(&SurfaceEdit::default(), &square()), Ok(square()));
        assert!(SurfaceEdit::default().is_none());
    }

    #[test]
    fn vertices_that_nothing_uses_go_away() {
        let edit = SurfaceEdit {
            moved: [(
                2,
                VertexShift {
                    position: Vec3::Z,
                    ..VertexShift::default()
                },
            )]
            .into(),
            removed: [1].into(),
            ..SurfaceEdit::default()
        };
        let mesh = apply(&edit, &square()).expect("a surface");
        assert_eq!((mesh.vertices.len(), &mesh.indices[..]), (3, &[0, 1, 2][..]));
        assert_eq!(mesh.vertices[2].position, Vec3::ONE);
        assert_eq!(mesh.vertices[2].joints[0], 5);
    }

    #[test]
    fn a_vertex_is_added_between_others() {
        let edit = SurfaceEdit {
            added: vec![AddedVertex {
                sources: vec![(source(0), 0.5), (source(3), 0.5)],
                shift: VertexShift {
                    position: Vec3::NEG_Y,
                    weights: vec![(1, -0.25), (2, 0.25)],
                    ..VertexShift::default()
                },
            }],
            faces: vec![vec![0, 3, 4]],
            ..SurfaceEdit::default()
        };
        let mesh = apply(&edit, &square()).expect("a surface");
        assert_eq!(mesh.indices[6..], [0, 3, 4]);
        let added = mesh.vertices[4];
        assert_eq!(added.position, Vec3::new(0.5, -1.0, 0.0));
        assert_eq!(added.coordinates, Vec2::new(0.5, 0.0));
        assert_eq!(
            (added.joints[..2].to_vec(), added.weights[..2].to_vec()),
            (vec![5, 6], vec![0.75, 0.25])
        );
    }

    #[test]
    fn a_surface_that_changes_its_shape_still_does() {
        let mut mesh = square();
        let raised = mesh
            .vertices
            .iter()
            .map(|vertex| vertex.position + Vec3::Z * vertex.position.x);
        mesh.shapes.forms = vec![raised.collect()];
        let edit = SurfaceEdit {
            moved: [(
                0,
                VertexShift {
                    position: Vec3::NEG_X,
                    ..VertexShift::default()
                },
            )]
            .into(),
            added: vec![AddedVertex {
                sources: vec![(source(0), 0.5), (source(3), 0.5)],
                shift: VertexShift::default(),
            }],
            faces: vec![vec![0, 3, 4]],
            ..SurfaceEdit::default()
        };
        let forms = apply(&edit, &mesh).expect("a surface").shapes.forms;
        assert_eq!(forms[0][0], Vec3::NEG_X);
        assert_eq!(forms[0][4], Vec3::new(0.5, 0.0, 0.5));
    }

    #[test]
    fn changes_that_do_not_fit_are_refused() {
        let refused = |edit: SurfaceEdit| apply(&edit, &square()).expect_err("no surface");
        let moved = SurfaceEdit {
            moved: [(9, VertexShift::default())].into(),
            ..SurfaceEdit::default()
        };
        assert_eq!(refused(moved), SurfaceEditError::MissingVertex { vertex: 9 });
        let removed = SurfaceEdit {
            removed: [2].into(),
            ..SurfaceEdit::default()
        };
        assert_eq!(
            refused(removed),
            SurfaceEditError::MissingTriangle { triangle: 2 }
        );
        let faces = SurfaceEdit {
            faces: vec![vec![0, 1, 8]],
            ..SurfaceEdit::default()
        };
        assert_eq!(refused(faces), SurfaceEditError::MissingCorner { corner: 8 });
    }
}
