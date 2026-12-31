use glam::{Vec2, Vec3, Vec4};

use super::{CornerOrigin, VertexKey};

/// A corner of a face, with what the other faces around its vertex may not share.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceCorner {
    /// Its vertex.
    pub vertex: VertexKey,
    /// Where the light sees it face.
    pub normal: Vec3,
    /// Its place on the image.
    pub coordinates: Vec2,
    /// Its colour and its opacity.
    pub colour: Vec4,
    /// What it comes from.
    pub origin: CornerOrigin,
}

impl FaceCorner {
    /// A white corner at a vertex.
    #[must_use]
    pub const fn new(vertex: VertexKey) -> Self {
        Self {
            vertex,
            normal: Vec3::ZERO,
            coordinates: Vec2::ZERO,
            colour: Vec4::ONE,
            origin: CornerOrigin::Own,
        }
    }

    /// The same corner at another vertex.
    #[must_use]
    pub fn at(&self, vertex: VertexKey) -> Self {
        Self {
            vertex,
            ..self.clone()
        }
    }

    /// A corner made of others, given their shares, at a vertex.
    #[must_use]
    pub fn blend<'a>(vertex: VertexKey, corners: impl Iterator<Item = (&'a Self, f32)> + Clone) -> Self {
        let sum = corners
            .clone()
            .fold(Self::nothing(vertex), |sum, (corner, share)| Self {
                normal: sum.normal + corner.normal * share,
                coordinates: sum.coordinates + corner.coordinates * share,
                colour: sum.colour + corner.colour * share,
                ..sum
            });
        Self {
            normal: sum.normal.normalize_or_zero(),
            origin: CornerOrigin::blend(corners.map(|(corner, share)| (&corner.origin, share))),
            ..sum
        }
    }

    fn nothing(vertex: VertexKey) -> Self {
        Self {
            colour: Vec4::ZERO,
            ..Self::new(vertex)
        }
    }
}

#[cfg(test)]
mod tests {
    use slotmap::KeyData;

    use super::*;

    #[test]
    fn a_corner_between_two_others_is_a_bit_of_both() {
        let vertex = VertexKey::from(KeyData::from_ffi(1));
        let corner = |normal, coordinates, colour| FaceCorner {
            normal,
            coordinates,
            colour,
            ..FaceCorner::new(vertex)
        };
        let first = corner(Vec3::X, Vec2::ZERO, Vec4::ONE);
        let second = corner(Vec3::Y, Vec2::new(4.0, 8.0), Vec4::ZERO);
        let between = FaceCorner::blend(vertex, [(&first, 0.75), (&second, 0.25)].into_iter());
        assert_eq!(between.coordinates, Vec2::new(1.0, 2.0));
        assert_eq!(between.colour, Vec4::splat(0.75));
        assert!(between.normal.is_normalized());
    }
}
