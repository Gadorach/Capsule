use super::{EdgeKey, FaceCorner, VertexKey};

/// A flat piece of a surface, with three corners or more, clockwise as seen from its front.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EditFace {
    /// The surface it belongs to, by its position in the model.
    pub surface: usize,
    /// Its corners.
    pub corners: Vec<FaceCorner>,
}

impl EditFace {
    /// Its vertices, in the order of its corners.
    pub fn vertices(&self) -> impl ExactSizeIterator<Item = VertexKey> + Clone {
        self.corners.iter().map(|corner| corner.vertex)
    }

    /// The two vertices of each of its sides, the side `n` going from the corner `n` to the next one.
    pub fn sides(&self) -> impl Iterator<Item = [VertexKey; 2]> {
        let count = self.corners.len();
        (0..count).map(move |side| [side, (side + 1) % count].map(|corner| self.corners[corner].vertex))
    }

    /// Its edges, in the order of its sides.
    pub fn edges(&self) -> impl Iterator<Item = EdgeKey> {
        self.sides().map(|[first, second]| EdgeKey::new(first, second))
    }

    /// The position of the corner that is at a vertex.
    #[must_use]
    pub fn corner_at(&self, vertex: VertexKey) -> Option<usize> {
        self.vertices().position(|other| other == vertex)
    }

    /// Whether it goes from a vertex to another one along one of its sides.
    #[must_use]
    pub fn goes(&self, from: VertexKey, to: VertexKey) -> bool {
        self.sides().any(|side| side == [from, to])
    }

    /// Makes it face the other way, its first corner staying the first.
    pub fn flip(&mut self) {
        if let Some((_, others)) = self.corners.split_first_mut() {
            others.reverse();
        }
        for corner in &mut self.corners {
            corner.normal = -corner.normal;
        }
    }
}

#[cfg(test)]
mod tests {
    use slotmap::KeyData;

    use super::*;

    #[test]
    fn a_face_that_is_flipped_goes_the_other_way() {
        let vertices = [1, 2, 3, 4].map(|vertex| VertexKey::from(KeyData::from_ffi(vertex)));
        let mut face = EditFace {
            surface: 0,
            corners: vertices.map(FaceCorner::new).into(),
        };
        let [first, second, third, fourth] = vertices;
        assert!(face.goes(fourth, first) && !face.goes(first, fourth));
        assert_eq!(face.edges().count(), 4);
        face.flip();
        assert!(face.vertices().eq([first, fourth, third, second]));
        assert!(face.goes(first, fourth));
        assert_eq!(face.corner_at(second), Some(3));
    }
}
