//! Geometry the tests start from.

use capsule_model::polygon::Polygon;
use glam::{Vec2, Vec3};

use super::EditMesh;
use super::element::{EditFace, EditVertex, FaceCorner, VertexKey};

/// Squares of 1 by 1 that look at Z, `width` along X by `height` along Y, with their vertices row by row.
pub fn grid(width: usize, height: usize) -> (EditMesh, Vec<VertexKey>) {
    let mut mesh = EditMesh::default();
    let places = (0..=height).flat_map(|y| (0..=width).map(move |x| Vec3::new(x as f32, y as f32, 0.0)));
    let vertices: Vec<_> = places
        .map(|position| {
            mesh.vertices.insert(EditVertex {
                position,
                ..EditVertex::default()
            })
        })
        .collect();
    let row = width + 1;
    for y in 0..height {
        for x in 0..width {
            let first = y * row + x;
            let corners = [first, first + row, first + row + 1, first + 1];
            let corners = corners.map(|corner| {
                let place = mesh.place(vertices[corner]);
                FaceCorner {
                    normal: Vec3::Z,
                    coordinates: Vec2::new(place.x / width as f32, place.y / height as f32),
                    ..FaceCorner::new(vertices[corner])
                }
            });
            mesh.add_face(EditFace {
                surface: 0,
                corners: corners.into(),
            });
        }
    }
    (mesh, vertices)
}

/// A cube of 2 by 2 by 2 around the origin, whose faces look outside.
pub fn cube() -> EditMesh {
    let mut mesh = EditMesh::default();
    let signs = [-1.0, 1.0];
    let vertices = [0, 1, 2, 3, 4, 5, 6, 7].map(|corner: usize| {
        let sign = |axis: usize| signs[(corner >> axis) & 1];
        mesh.vertices.insert(EditVertex {
            position: Vec3::new(sign(0), sign(1), sign(2)),
            ..EditVertex::default()
        })
    });
    let faces = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
    ];
    for corners in faces {
        let mut face = EditFace {
            surface: 0,
            corners: corners.map(|corner| FaceCorner::new(vertices[corner])).into(),
        };
        let places = face.vertices().map(|vertex| mesh.place(vertex)).collect();
        let polygon = Polygon { places };
        if polygon.normal().dot(polygon.centre()) < 0.0 {
            face.flip();
        }
        for corner in &mut face.corners {
            corner.normal = polygon.centre().normalize();
        }
        mesh.add_face(face);
    }
    mesh
}
