use std::collections::HashMap;

use glam::{Vec2, Vec3};

use super::covered_area::CoveredArea;

/// How far beside an edge something has to be seen for the edge to be inside, in cells of what is covered.
const REACH: f32 = 2.0;
/// Where an edge is looked at, from its start to its end.
const LOOKED_AT: [f32; 3] = [0.1, 0.5, 0.9];

/// An edge of some triangles, on a picture.
#[derive(Debug)]
struct SeenEdge {
    ends: [Vec3; 2],
    seen: [Vec2; 2],
    /// Whether something of it is on its left, then on its right.
    sides: [bool; 2],
}

impl SeenEdge {
    /// Whether everything that has it is on the same side of it, or a single triangle has it.
    fn is_last(&self) -> bool {
        self.sides[0] != self.sides[1]
    }

    /// Whether nothing is seen on one of its sides.
    fn is_around(&self, area: &CoveredArea) -> bool {
        let [from, to] = self.seen;
        let aside = (to - from).perp().normalize_or_zero() * area.cell * REACH;
        let mut places = LOOKED_AT.into_iter().map(|share| from.lerp(to, share));
        places.any(|place| !area.has(place + aside) || !area.has(place - aside))
    }
}

/// The edges around some triangles on a picture, whichever side of them is seen.
///
/// `seen` tells where a place is on the picture, or nothing when it is behind it.
#[must_use]
pub fn silhouette(triangles: &[[Vec3; 3]], seen: impl Fn(Vec3) -> Option<Vec2>) -> Vec<[Vec3; 2]> {
    let mut positions = HashMap::<[[u32; 3]; 2], usize>::new();
    let mut edges = Vec::<SeenEdge>::new();
    let mut shown = Vec::with_capacity(triangles.len());
    for corners in triangles {
        let [Some(first), Some(second), Some(third)] = corners.map(&seen) else {
            continue;
        };
        let on_picture = [first, second, third];
        shown.push(on_picture);
        for third in 0..corners.len() {
            let ends = [(third + 1) % corners.len(), (third + 2) % corners.len()];
            let mut key = ends.map(|end| bits(corners[end]));
            if key[0] == key[1] {
                continue;
            }
            key.sort_unstable();
            let position = *positions.entry(key).or_insert(edges.len());
            if position == edges.len() {
                edges.push(SeenEdge {
                    ends: ends.map(|end| corners[end]),
                    seen: ends.map(|end| on_picture[end]),
                    sides: [false; 2],
                });
            }
            let edge = &mut edges[position];
            let [from, to] = edge.seen;
            let side = (to - from).perp_dot(on_picture[third] - from);
            edge.sides[usize::from(side > 0.0)] = true;
        }
    }
    let Some(area) = CoveredArea::of(&shown) else {
        return Vec::new();
    };
    let around = edges
        .into_iter()
        .filter(|edge| edge.is_last() && edge.is_around(&area));
    around.map(|edge| edge.ends).collect()
}

/// What tells a place from another one, both zeros being the same.
fn bits(place: Vec3) -> [u32; 3] {
    (place + Vec3::ZERO).to_array().map(f32::to_bits)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A corner of a cube of side 2 around the start, by the signs of its place.
    fn corner(number: usize) -> Vec3 {
        let sign = |bit: usize| if number >> bit & 1 == 1 { 1.0 } else { -1.0 };
        Vec3::new(sign(0), sign(1), sign(2))
    }

    fn cube() -> Vec<[Vec3; 3]> {
        let sides = [
            [0, 1, 3, 2],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 3, 7, 6],
            [0, 2, 6, 4],
            [1, 3, 7, 5],
        ];
        let triangles = sides.iter().flat_map(|[first, second, third, last]| {
            [[first, second, third], [first, third, last]]
                .map(|corners| corners.map(|number| corner(*number)))
        });
        triangles.collect()
    }

    /// A picture seen along Z.
    fn ahead(place: Vec3) -> Option<Vec2> {
        Some(place.truncate())
    }

    /// A picture seen from a corner of the cube.
    fn from_corner(place: Vec3) -> Option<Vec2> {
        let across = Vec3::new(1.0, -1.0, 0.0).normalize();
        let up = Vec3::new(-1.0, -1.0, 2.0).normalize();
        Some(Vec2::new(place.dot(across), place.dot(up)))
    }

    #[test]
    fn a_square_has_its_four_sides_without_what_cuts_it() {
        assert_eq!(silhouette(&cube()[..2], ahead).len(), 4);
    }

    #[test]
    fn a_cube_seen_from_a_corner_is_a_hexagon() {
        let edges = silhouette(&cube(), from_corner);
        assert_eq!(edges.len(), 6);
        // The nearest corner and the farthest one are inside.
        let ends = edges.iter().flatten();
        assert!(ends.into_iter().all(|end| end.element_sum().abs() < 2.0));
    }

    #[test]
    fn what_is_in_front_of_something_larger_has_no_edge() {
        let mut triangles = cube()[..2].to_vec();
        let small = triangles.clone().into_iter();
        triangles.extend(small.map(|corners| corners.map(|place| place / 2.0)));
        assert_eq!(silhouette(&triangles, ahead).len(), 4);
        assert!(silhouette(&triangles, |_| None).is_empty());
    }
}
