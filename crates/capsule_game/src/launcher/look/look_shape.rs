use std::collections::BTreeMap;

use capsule_model::mesh::{CORNERS_PER_TRIANGLE, Mesh};
use egui::Vec2;

/// Least square of the length of two directions together, for a sharp corner not to move too far.
const LEAST_TOGETHER: f32 = 0.5;

/// A flat shape as large as a circle whose radius is 1.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LookShape {
    /// Its corners, their height going down.
    pub corners: Vec<Vec2>,
    /// The corners of its triangles, three by three.
    pub triangles: Vec<u32>,
    /// The two corners of each of the lines around it.
    pub rim: Vec<[u32; 2]>,
    /// How each corner moves when what is around the shape goes away from it by 1, those inside staying there.
    pub outward: Vec<Vec2>,
}

impl From<&Mesh> for LookShape {
    fn from(mesh: &Mesh) -> Self {
        let mut shape = Self::default();
        let mut known = BTreeMap::new();
        let mut sides = BTreeMap::<[u32; 2], (usize, u32)>::new();
        let places: Vec<_> = mesh.vertices.iter().map(|vertex| vertex.position).collect();
        let (triangles, _) = mesh.indices.as_chunks::<CORNERS_PER_TRIANGLE>();
        for triangle in triangles {
            let triangle = triangle.map(|corner| {
                let place = places[corner as usize];
                // The same corner can be there once for each of the surfaces around it.
                *known
                    .entry([place.x, place.y].map(f32::to_bits))
                    .or_insert_with(|| {
                        shape.corners.push(Vec2::new(place.x, -place.y));
                        (shape.corners.len() - 1) as u32
                    })
            });
            for side in 0..CORNERS_PER_TRIANGLE {
                let (first, second) = (triangle[side], triangle[(side + 1) % CORNERS_PER_TRIANGLE]);
                let opposite = triangle[(side + 2) % CORNERS_PER_TRIANGLE];
                let (count, across) = sides.entry([first.min(second), first.max(second)]).or_default();
                *count += 1;
                *across = opposite;
            }
            shape.triangles.extend(triangle);
        }
        // A side that two triangles share is inside.
        let mut together = vec![Vec2::ZERO; shape.corners.len()];
        for (side, (_, opposite)) in sides.into_iter().filter(|(_, (count, _))| *count == 1) {
            let [first, second, opposite] =
                [side[0], side[1], opposite].map(|corner| shape.corners[corner as usize]);
            let across = (second - first).normalized().rot90();
            let is_inward = across.dot(opposite - first) > 0.0;
            for corner in side {
                together[corner as usize] += if is_inward { -across } else { across };
            }
            shape.rim.push(side);
        }
        let outward = together
            .into_iter()
            .map(|both| both * 2.0 / both.length_sq().max(LEAST_TOGETHER));
        shape.outward = outward.collect();
        shape
    }
}

#[cfg(test)]
mod tests {
    use capsule_model::mesh::{JOINTS_PER_VERTEX, Vertex};
    use glam::Vec3;

    use super::*;

    #[test]
    fn a_line_goes_around_a_shape_and_not_through_it() {
        let corner = |x: f32, y: f32| Vertex {
            position: Vec3::new(x, y, 0.0),
            normal: Vec3::Z,
            coordinates: glam::Vec2::ZERO,
            colour: glam::Vec4::ONE,
            joints: [0; JOINTS_PER_VERTEX],
            weights: [0.0; JOINTS_PER_VERTEX],
        };
        // Two triangles that have corners of their own where they touch.
        let square = Mesh {
            vertices: vec![
                corner(0.0, 0.0),
                corner(1.0, 0.0),
                corner(1.0, 1.0),
                corner(0.0, 0.0),
                corner(1.0, 1.0),
                corner(0.0, 1.0),
            ],
            indices: (0..6).collect(),
            ..Mesh::default()
        };
        let shape = LookShape::from(&square);
        assert_eq!(shape.corners.len(), 4);
        assert_eq!(shape.triangles.len(), 6);
        assert_eq!(shape.rim, [[0, 1], [0, 3], [1, 2], [2, 3]]);
        assert_eq!(shape.corners[2], Vec2::new(1.0, -1.0));
        let outward = [[-1.0, 1.0], [1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]];
        assert_eq!(shape.outward, outward.map(Vec2::from));
    }
}
