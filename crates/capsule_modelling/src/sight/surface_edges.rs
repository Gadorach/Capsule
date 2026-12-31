use std::collections::HashSet;

use capsule_model::mesh::{CORNERS_PER_TRIANGLE, Mesh};

/// The edges of the triangles of a surface, once each, by the positions of their vertices.
///
/// Vertices at the same place are the same one, so that the seams between images do not double the edges.
#[must_use]
pub fn surface_edges(mesh: &Mesh) -> Vec<[u32; 2]> {
    let place = |vertex: u32| {
        let vertex = mesh.vertices.get(vertex as usize);
        vertex.map(|vertex| vertex.position.to_array().map(f32::to_bits))
    };
    let mut seen = HashSet::new();
    let (triangles, _) = mesh.indices.as_chunks::<CORNERS_PER_TRIANGLE>();
    let edges = triangles.iter().flat_map(|corners| {
        let count = corners.len();
        (0..count).map(move |corner| [corners[corner], corners[(corner + 1) % count]])
    });
    edges
        .filter(|[start, end]| {
            let (start, end) = (place(*start), place(*end));
            start != end && seen.insert(if start < end { [start, end] } else { [end, start] })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use capsule_model::mesh::{FaceCulling, MeshShapes, Vertex};
    use glam::{Vec2, Vec3, Vec4};

    use super::*;

    #[test]
    fn an_edge_between_two_triangles_is_there_once() {
        let vertex = |position| Vertex {
            position,
            normal: Vec3::Z,
            coordinates: Vec2::ZERO,
            colour: Vec4::ONE,
            joints: [0; 4],
            weights: [1.0, 0.0, 0.0, 0.0],
        };
        let mesh = Mesh {
            part: 0,
            joint: 0,
            material: 0,
            culling: FaceCulling::None,
            // The second triangle has vertices of its own.
            vertices: [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::X, Vec3::ONE, Vec3::Y]
                .map(vertex)
                .into(),
            indices: vec![0, 1, 2, 3, 4, 5],
            shapes: MeshShapes::default(),
        };
        assert_eq!(surface_edges(&mesh), [[0, 1], [1, 2], [2, 0], [3, 4], [4, 5]]);
    }
}
