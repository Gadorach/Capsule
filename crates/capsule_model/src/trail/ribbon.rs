use glam::{Affine3A, Vec3};

use super::natural_curve::NaturalCurve;
use crate::mesh::{Mesh, Vertex};

/// Parts a ribbon is made of, whatever the number of places it goes through.
pub const RIBBON_PARTS: usize = 32;

/// A ribbon stretched through the places of a trail.
#[derive(Debug, Clone, PartialEq)]
pub struct Ribbon {
    /// Where it starts.
    pub start: Vec3,
    /// Its vertices, relative to its start.
    pub vertices: Vec<Vertex>,
}

impl Ribbon {
    /// Stretches a mesh through some places, from the last one on, or gives nothing when there are not enough of them.
    ///
    /// `base` is the transform to the world of what the places are relative to.
    #[must_use]
    pub fn through(places: &[[Vec3; 2]], base: Affine3A, mesh: &Mesh) -> Option<Self> {
        let rows = rows(places, base);
        let &[start, _] = rows.first()?;
        // The last row fills what the ribbon has too much.
        let last = *rows.last()?;
        let shown = rows.into_iter().chain(std::iter::repeat(last)).flatten();
        let mut vertices = mesh.vertices.to_vec();
        for (vertex, place) in vertices.iter_mut().zip(shown) {
            vertex.position = place - start;
        }
        Some(Self { start, vertices })
    }
}

/// The places of the two edges of the ribbon in the world, along the curves that go through those of the trail.
fn rows(places: &[[Vec3; 2]], base: Affine3A) -> Vec<[Vec3; 2]> {
    let Some(parts) = places.len().checked_sub(1).filter(|&parts| parts > 0) else {
        return Vec::new();
    };
    let steps = (RIBBON_PARTS / parts).max(1);
    let edges = [0, 1].map(|edge| NaturalCurve::through(places.iter().map(|place| place[edge]).collect()));
    let rows = (0..parts).flat_map(|part| (0..steps).map(move |step| (part, step as f32 / steps as f32)));
    let rows = rows.filter_map(|(part, share)| {
        let [first, second] = &edges;
        let row = [first.at(part, share)?, second.at(part, share)?];
        Some(row.map(|place| base.transform_point3(place)))
    });
    rows.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ribbon_has_the_same_number_of_parts_whatever_its_places() {
        let places = |count: usize| -> Vec<_> {
            let places = (0..count).map(|place| Vec3::X * place as f32);
            places.map(|place| [place, place + Vec3::Y]).collect()
        };
        let count = |count| rows(&places(count), Affine3A::IDENTITY).len();
        assert_eq!(count(5), 32);
        assert_eq!(count(9), 32);
        assert_eq!(count(16), 30);
        assert_eq!(count(0), 0);
    }

    #[test]
    fn the_places_that_go_with_a_base_are_moved_with_it() {
        let places = [[Vec3::ZERO, Vec3::Y], [Vec3::X, Vec3::ONE]];
        let rows = rows(&places, Affine3A::from_translation(Vec3::Z));
        assert_eq!(rows[0], [Vec3::Z, Vec3::new(0.0, 1.0, 1.0)]);
    }
}
