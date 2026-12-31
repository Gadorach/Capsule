use glam::{Vec2, Vec3};

use super::{Polygon, face_triangles};

/// Where a place is in a face, as shares of three of its corners that add up to 1.
///
/// A place outside the face has negative shares.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolygonSample {
    /// The corners, with their shares.
    pub shares: [(usize, f32); 3],
}

impl PolygonSample {
    /// Finds a place in a face, that of the plane of the face when it is above or under it.
    #[must_use]
    pub fn new(polygon: &Polygon, place: Vec3) -> Option<Self> {
        let mut nearest: Option<(f32, Self)> = None;
        for corners in face_triangles(polygon) {
            let Some(shares) = shares(corners.map(|corner| polygon.places[corner]), place) else {
                continue;
            };
            let outside = -shares.into_iter().fold(0.0, f32::min);
            if nearest.is_none_or(|(nearest, _)| outside < nearest) {
                let [first, second, third] = corners;
                let shares = [(first, shares[0]), (second, shares[1]), (third, shares[2])];
                nearest = Some((outside, Self { shares }));
            }
        }
        nearest.map(|(_, sample)| sample)
    }
}

/// The shares of the corners of a triangle at a place, or nothing when it has no area.
fn shares([first, second, third]: [Vec3; 3], place: Vec3) -> Option<[f32; 3]> {
    let (side, other, to_place) = (second - first, third - first, place - first);
    let normal = side.cross(other);
    let area = normal.length_squared();
    let shares = Vec2::new(
        to_place.cross(other).dot(normal),
        side.cross(to_place).dot(normal),
    ) / area;
    shares
        .is_finite()
        .then_some([1.0 - shares.x - shares.y, shares.x, shares.y])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Polygon {
        Polygon {
            places: vec![Vec3::ZERO, Vec3::Y, Vec3::new(1.0, 1.0, 0.0), Vec3::X],
        }
    }

    fn found(place: Vec3) -> Vec3 {
        let sample = PolygonSample::new(&square(), place).expect("a place");
        let places = sample
            .shares
            .iter()
            .map(|(corner, share)| square().places[*corner] * *share);
        places.sum()
    }

    #[test]
    fn a_place_is_found_in_a_face() {
        for place in [
            Vec3::new(0.2, 0.9, 0.0),
            Vec3::new(0.7, 0.1, 0.0),
            Vec3::new(1.5, 0.5, 0.0),
        ] {
            assert!(found(place).abs_diff_eq(place, 1e-6));
        }
        let above = found(Vec3::new(0.5, 0.25, 3.0));
        assert!(above.abs_diff_eq(Vec3::new(0.5, 0.25, 0.0), 1e-6));
    }

    #[test]
    fn a_face_without_any_area_has_no_place() {
        let line = Polygon {
            places: vec![Vec3::ZERO, Vec3::X, Vec3::X * 2.0],
        };
        assert_eq!(PolygonSample::new(&line, Vec3::X), None);
    }
}
