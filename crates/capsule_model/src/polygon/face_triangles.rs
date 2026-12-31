use earcut::Earcut;
use glam::Vec3;

use super::Polygon;

/// The triangles a face is drawn with, by the positions of its corners, in the same order as them.
///
/// A face with four corners is cut from its first one to its third one unless it folds there, so that two triangles
/// joined along that line give the same ones again.
#[must_use]
pub fn face_triangles(polygon: &Polygon) -> Vec<[usize; 3]> {
    match polygon.places.len() {
        0..3 => Vec::new(),
        3 => vec![[0, 1, 2]],
        4 if folds(polygon) => vec![[0, 1, 3], [1, 2, 3]],
        4 => vec![[0, 1, 2], [0, 2, 3]],
        count => {
            let mut corners: Vec<usize> = Vec::new();
            let flat = polygon.flattened().into_iter().map(|place| place.to_array());
            Earcut::new().earcut(flat, &[], &mut corners);
            let (triangles, _) = corners.as_chunks();
            if triangles.is_empty() {
                (1..count - 1).map(|corner| [0, corner, corner + 1]).collect()
            } else {
                triangles.iter().map(|triangle| ordered(*triangle)).collect()
            }
        }
    }
}

/// A triangle in the order of the corners of its face.
fn ordered(mut triangle: [usize; 3]) -> [usize; 3] {
    let descents =
        (0..triangle.len()).filter(|corner| triangle[*corner] > triangle[(corner + 1) % triangle.len()]);
    if descents.count() > 1 {
        triangle.swap(1, 2);
    }
    let least = (0..triangle.len()).min_by_key(|corner| triangle[*corner]);
    triangle.rotate_left(least.unwrap_or_default());
    triangle
}

/// Whether cutting a face with four corners from the first one to the third one puts its halves over each other.
fn folds(polygon: &Polygon) -> bool {
    let half = |corners: [usize; 3]| {
        let places = corners.map(|corner| polygon.places.get(corner).copied().unwrap_or(Vec3::ZERO));
        Polygon {
            places: places.into(),
        }
        .area_vector()
    };
    half([0, 1, 2]).dot(half([0, 2, 3])) < 0.0 && half([0, 1, 3]).dot(half([1, 2, 3])) > 0.0
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;

    fn polygon(places: &[[f32; 2]]) -> Polygon {
        let places = places.iter().map(|place| Vec2::from(*place).extend(1.0));
        Polygon {
            places: places.collect(),
        }
    }

    fn areas(polygon: &Polygon) -> Vec<Vec3> {
        let triangles = face_triangles(polygon).into_iter();
        let places = triangles.map(|triangle| triangle.map(|corner| polygon.places[corner]).to_vec());
        places.map(|places| Polygon { places }.area_vector()).collect()
    }

    #[test]
    fn a_square_is_cut_from_its_first_corner() {
        let square = polygon(&[[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]]);
        assert_eq!(face_triangles(&square), [[0, 1, 2], [0, 2, 3]]);
    }

    #[test]
    fn a_dart_is_cut_from_its_hollow() {
        let dart = polygon(&[[0.0, 2.0], [1.0, 0.0], [0.0, 0.5], [-1.0, 0.0]]);
        assert_eq!(face_triangles(&dart), [[0, 1, 2], [0, 2, 3]]);
        let turned = polygon(&[[1.0, 0.0], [0.0, 0.5], [-1.0, 0.0], [0.0, 2.0]]);
        assert_eq!(face_triangles(&turned), [[0, 1, 3], [1, 2, 3]]);
    }

    #[test]
    fn a_hollow_face_is_cut_into_triangles_that_look_the_same_way() {
        let shape = polygon(&[
            [0.0, 0.0],
            [0.0, 3.0],
            [1.0, 3.0],
            [1.0, 1.0],
            [3.0, 1.0],
            [3.0, 0.0],
        ]);
        let areas = areas(&shape);
        assert_eq!(areas.len(), 4);
        assert!(areas.iter().all(|area| area.z > 0.0), "{areas:?}");
        let whole: Vec3 = areas.iter().sum();
        assert!((whole.z - 5.0).abs() < 1e-5);
    }

    #[test]
    fn a_line_is_not_a_face() {
        assert!(face_triangles(&polygon(&[[0.0, 0.0], [1.0, 0.0]])).is_empty());
    }
}
