use super::{FaceCulling, MeshShapes, Vertex};

/// Corners of a triangle.
pub const CORNERS_PER_TRIANGLE: usize = 3;

/// Least height of a triangle that shows something, as a share of its longest side.
const LEAST_HEIGHT: f32 = 1.0e-5;

/// Triangles that share a material.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mesh {
    /// Part of the model the mesh belongs to, the body being part 0.
    pub part: usize,
    /// Joint that shows the mesh or hides it.
    pub joint: usize,
    /// Position of the material in the model.
    pub material: usize,
    /// Side left out when drawing.
    pub culling: FaceCulling,
    /// Corners.
    pub vertices: Vec<Vertex>,
    /// Corners of each triangle, three by three, clockwise seen from the front.
    pub indices: Vec<u32>,
    /// Forms it takes one after the other.
    pub shapes: MeshShapes,
}

impl Mesh {
    /// Whether a triangle shows something, those whose corners are in a line having no area.
    #[must_use]
    pub fn has_area(&self, triangle: &[u32; CORNERS_PER_TRIANGLE]) -> bool {
        let places = triangle.map(|corner| self.vertices.get(corner as usize).map(|vertex| vertex.position));
        let [Some(first), Some(second), Some(third)] = places else {
            return false;
        };
        let sides = [second - first, third - second, first - third];
        let longest = sides.iter().map(|side| side.length_squared()).fold(0.0, f32::max);
        sides[0].cross(sides[1]).length() > longest * LEAST_HEIGHT
    }

    /// Memory its corners take, in bytes.
    #[must_use]
    pub fn byte_count(&self) -> usize {
        let forms = self.shapes.forms.iter().map(|form| size_of_val(form.as_slice()));
        size_of_val(self.vertices.as_slice()) + size_of_val(self.indices.as_slice()) + forms.sum::<usize>()
    }
}

#[cfg(test)]
mod tests {
    use glam::{Vec2, Vec3, Vec4};

    use super::*;

    #[test]
    fn corners_in_a_line_show_nothing() {
        let places = [Vec3::ZERO, Vec3::X, Vec3::X * 100.0, Vec3::Y];
        let vertices = places.map(|position| Vertex {
            position,
            normal: Vec3::Z,
            coordinates: Vec2::ZERO,
            colour: Vec4::ONE,
            joints: [0; _],
            weights: [1.0, 0.0, 0.0, 0.0],
        });
        let mesh = Mesh {
            vertices: vertices.into(),
            ..Mesh::default()
        };
        assert!(mesh.has_area(&[0, 1, 3]));
        assert!(!mesh.has_area(&[0, 1, 2]) && !mesh.has_area(&[0, 0, 3]));
        assert!(!mesh.has_area(&[0, 1, 9]));
    }
}
