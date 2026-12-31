use std::f32::consts::{GOLDEN_RATIO, PI, TAU};

use glam::{Vec2, Vec3};

use super::ShapeKind;

/// Fewest sides of a round shape.
const LEAST_SIDES: usize = 3;
/// Radius of the section of a ring, as a share of that of the ring.
const TUBE: f32 = 0.35;
/// Most times the triangles of a round ball are cut, since each one makes four times as many of them.
const MOST_ROUNDS: usize = 4;
/// Sides of a round ball for each time its triangles are cut.
const SIDES_PER_ROUND: usize = 8;

/// The corner of a face, with its place on the image.
pub(super) type ShapeCorner = (usize, Vec2);

/// A shape around the origin whose reach is 1, with faces that are clockwise from outside.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct ShapeModel {
    /// The places of its vertices.
    pub(super) places: Vec<Vec3>,
    /// The corners of its faces.
    pub(super) faces: Vec<Vec<ShapeCorner>>,
}

impl ShapeModel {
    /// Builds a shape with a number of sides.
    pub(super) fn new(kind: ShapeKind, sides: usize) -> Self {
        let sides = sides.max(LEAST_SIDES);
        let mut shape = Self::default();
        match kind {
            ShapeKind::Plane => shape.add_plane(),
            ShapeKind::Cube => shape.add_cube(),
            ShapeKind::Circle => shape.add_disc(sides, 0.0, true),
            ShapeKind::Sphere => shape.add_sphere(sides, sides / 2),
            ShapeKind::RoundSphere => shape.add_round_sphere((sides / SIDES_PER_ROUND).min(MOST_ROUNDS)),
            ShapeKind::Cylinder => shape.add_cylinder(sides),
            ShapeKind::Cone => shape.add_cone(sides),
            ShapeKind::Torus => shape.add_torus(sides, sides / 2),
        }
        shape
    }

    fn add_plane(&mut self) {
        let corners = [Vec2::ZERO, Vec2::Y, Vec2::ONE, Vec2::X];
        self.places
            .extend(corners.map(|corner| Vec3::new(corner.x * 2.0 - 1.0, 0.0, corner.y * 2.0 - 1.0)));
        // Seen from above, X goes right and Z goes down.
        self.faces
            .push([1, 0, 3, 2].map(|corner| (corner, corners[corner])).into());
    }

    fn add_cube(&mut self) {
        let sign = |corner: usize, axis: usize| if (corner >> axis) & 1 == 1 { 1.0 } else { -1.0 };
        self.places
            .extend((0..8).map(|corner| Vec3::from_array(std::array::from_fn(|axis| sign(corner, axis)))));
        // Each face from its top left corner, as it is seen from outside.
        let faces = [
            [6, 7, 5, 4],
            [3, 2, 0, 1],
            [7, 3, 1, 5],
            [2, 6, 4, 0],
            [2, 3, 7, 6],
            [4, 5, 1, 0],
        ];
        let image = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
        self.faces
            .extend(faces.map(|corners| corners.into_iter().zip(image).collect::<Vec<_>>()));
    }

    /// A ring of vertices around Y, seen from above clockwise.
    fn add_ring(&mut self, sides: usize, radius: f32, height: f32) -> usize {
        let first = self.places.len();
        self.places.extend((0..sides).map(|side| {
            let (sin, cos) = (TAU * side as f32 / sides as f32).sin_cos();
            Vec3::new(sin * radius, height, -cos * radius)
        }));
        first
    }

    /// A disc that looks up or down.
    fn add_disc(&mut self, sides: usize, height: f32, looks_up: bool) {
        let first = self.add_ring(sides, 1.0, height);
        self.add_lid(first, sides, looks_up);
    }

    /// The face of a ring that is already there.
    fn add_lid(&mut self, first: usize, sides: usize, looks_up: bool) {
        let corner = |side: usize| {
            let place = self.places[first + side];
            let across = if looks_up { place.z } else { -place.z };
            (first + side, Vec2::new(place.x, across) / 2.0 + 0.5)
        };
        let mut corners: Vec<_> = (0..sides).map(corner).collect();
        if !looks_up {
            corners.reverse();
        }
        self.faces.push(corners);
    }

    /// Faces between two rings, the first one being above.
    fn add_belt(&mut self, [above, below]: [usize; 2], sides: usize, images: [f32; 2]) {
        for side in 0..sides {
            let next = (side + 1) % sides;
            let [start, end] = [side, side + 1].map(|side| side as f32 / sides as f32);
            self.faces.push(vec![
                (above + next, Vec2::new(end, images[0])),
                (above + side, Vec2::new(start, images[0])),
                (below + side, Vec2::new(start, images[1])),
                (below + next, Vec2::new(end, images[1])),
            ]);
        }
    }

    /// Triangles between a ring and a point above it or under it.
    fn add_point(&mut self, ring: usize, sides: usize, place: Vec3, images: [f32; 2]) {
        let point = self.places.len();
        self.places.push(place);
        let is_above = place.y > self.places[ring].y;
        for side in 0..sides {
            let next = (side + 1) % sides;
            let [start, end] = [side, side + 1].map(|side| side as f32 / sides as f32);
            let mut corners = vec![
                (point, Vec2::new(f32::midpoint(start, end), images[0])),
                (ring + side, Vec2::new(start, images[1])),
                (ring + next, Vec2::new(end, images[1])),
            ];
            if !is_above {
                corners.reverse();
            }
            self.faces.push(corners);
        }
    }

    fn add_sphere(&mut self, sides: usize, rings: usize) {
        let rings = rings.max(2);
        let share = |ring: usize| ring as f32 / rings as f32;
        let circles: Vec<_> = (1..rings)
            .map(|ring| {
                let (sin, cos) = (PI * share(ring)).sin_cos();
                self.add_ring(sides, sin, cos)
            })
            .collect();
        self.add_point(circles[0], sides, Vec3::Y, [0.0, share(1)]);
        for (ring, pair) in circles.windows(2).enumerate() {
            self.add_belt([pair[0], pair[1]], sides, [share(ring + 1), share(ring + 2)]);
        }
        self.add_point(circles[rings - 2], sides, Vec3::NEG_Y, [1.0, share(rings - 1)]);
    }

    fn add_cylinder(&mut self, sides: usize) {
        let above = self.add_ring(sides, 1.0, 1.0);
        let below = self.add_ring(sides, 1.0, -1.0);
        self.add_belt([above, below], sides, [0.0, 1.0]);
        self.add_lid(above, sides, true);
        self.add_lid(below, sides, false);
    }

    fn add_cone(&mut self, sides: usize) {
        let below = self.add_ring(sides, 1.0, -1.0);
        self.add_point(below, sides, Vec3::Y, [0.0, 1.0]);
        self.add_lid(below, sides, false);
    }

    fn add_torus(&mut self, sides: usize, section: usize) {
        let section = section.max(LEAST_SIDES);
        let middle = 1.0 / (1.0 + TUBE);
        let rings: Vec<_> = (0..section)
            .map(|ring| {
                let (sin, cos) = (TAU * ring as f32 / section as f32).sin_cos();
                self.add_ring(sides, middle * (1.0 + TUBE * sin), middle * TUBE * cos)
            })
            .collect();
        for ring in 0..section {
            let pair = [rings[ring], rings[(ring + 1) % section]];
            let images = [ring, ring + 1].map(|ring| ring as f32 / section as f32);
            self.add_belt(pair, sides, images);
        }
    }

    fn add_round_sphere(&mut self, rounds: usize) {
        let corners = [
            [-1.0, GOLDEN_RATIO],
            [1.0, GOLDEN_RATIO],
            [-1.0, -GOLDEN_RATIO],
            [1.0, -GOLDEN_RATIO],
        ];
        let places = corners
            .into_iter()
            .map(|[x, y]| Vec3::new(x, y, 0.0))
            .chain(corners.into_iter().map(|[y, z]| Vec3::new(0.0, y, z)))
            .chain(corners.into_iter().map(|[z, x]| Vec3::new(x, 0.0, z)));
        self.places.extend(places.map(Vec3::normalize));
        // Three corners make a face when they are the nearest to one another.
        let side = self.places[0].distance(self.places[1]) * 1.01;
        let is_side =
            |places: &[Vec3], first: usize, second: usize| places[first].distance(places[second]) < side;
        let mut triangles = Vec::new();
        for first in 0..self.places.len() {
            for second in first + 1..self.places.len() {
                for third in second + 1..self.places.len() {
                    let places = &self.places;
                    if is_side(places, first, second)
                        && is_side(places, second, third)
                        && is_side(places, first, third)
                    {
                        triangles.push([first, second, third]);
                    }
                }
            }
        }
        for _ in 0..rounds {
            triangles = self.cut_triangles(&triangles);
        }
        for triangle in triangles {
            let [first, second, third] = triangle.map(|corner| self.places[corner]);
            let looks_inside = (third - first).cross(second - first).dot(first) < 0.0;
            let [first, second, third] = triangle;
            let round = if looks_inside {
                [first, third, second]
            } else {
                [first, second, third]
            };
            let images = round_images(round.map(|corner| self.places[corner]));
            self.faces.push(round.into_iter().zip(images).collect());
        }
    }

    /// Cuts triangles into four, with the new vertices on the ball.
    fn cut_triangles(&mut self, triangles: &[[usize; 3]]) -> Vec<[usize; 3]> {
        let mut middles = std::collections::BTreeMap::new();
        let mut cut = Vec::new();
        for [first, second, third] in triangles.iter().copied() {
            let mut middle = |one: usize, other: usize| {
                *middles
                    .entry([one.min(other), one.max(other)])
                    .or_insert_with(|| {
                        self.places
                            .push((self.places[one] + self.places[other]).normalize());
                        self.places.len() - 1
                    })
            };
            let sides = [middle(first, second), middle(second, third), middle(third, first)];
            cut.extend([
                [first, sides[0], sides[2]],
                [second, sides[1], sides[0]],
                [third, sides[2], sides[1]],
                sides,
            ]);
        }
        cut
    }
}

/// The places of a triangle of a ball on an image that goes around it, without being cut by the seam.
fn round_images(places: [Vec3; 3]) -> [Vec2; 3] {
    let image = |place: Vec3| {
        Vec2::new(
            place.x.atan2(-place.z) / TAU,
            place.y.clamp(-1.0, 1.0).acos() / PI,
        )
    };
    let images = places.map(image);
    images.map(|image| {
        let turns = (images[0].x - image.x).round();
        Vec2::new(image.x + turns, image.y)
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use capsule_model::polygon::Polygon;

    use super::*;

    const SIDES: usize = 16;

    fn polygons(shape: &ShapeModel) -> impl Iterator<Item = Polygon> {
        shape.faces.iter().map(|face| Polygon {
            places: face.iter().map(|(corner, _)| shape.places[*corner]).collect(),
        })
    }

    #[test]
    fn every_solid_is_closed_and_looks_outside() {
        for kind in ShapeKind::ALL {
            let shape = ShapeModel::new(kind, SIDES);
            if matches!(kind, ShapeKind::Plane | ShapeKind::Circle) {
                assert_eq!(shape.faces.len(), 1, "{kind:?}");
                assert_eq!(
                    polygons(&shape).next().expect("a face").normal(),
                    Vec3::Y,
                    "{kind:?}"
                );
                continue;
            }
            let mut sides: BTreeMap<[usize; 2], i32> = BTreeMap::new();
            for face in &shape.faces {
                for side in 0..face.len() {
                    let [start, end] = [side, (side + 1) % face.len()].map(|corner| face[corner].0);
                    *sides.entry([start, end]).or_default() += 1;
                    *sides.entry([end, start]).or_default() -= 1;
                }
            }
            assert!(sides.values().all(|count| *count == 0), "{kind:?}");
            let volume: f32 = polygons(&shape)
                .map(|face| face.centre().dot(face.area_vector()) / 3.0)
                .sum();
            assert!(volume > 0.5, "{kind:?} {volume}");
        }
    }

    #[test]
    fn a_ball_is_round() {
        for kind in [ShapeKind::Sphere, ShapeKind::RoundSphere] {
            let shape = ShapeModel::new(kind, SIDES);
            assert!(
                shape
                    .places
                    .iter()
                    .all(|place| (place.length() - 1.0).abs() < 1e-5)
            );
        }
        assert_eq!(ShapeModel::new(ShapeKind::RoundSphere, SIDES).faces.len(), 320);
    }

    #[test]
    fn the_images_of_a_shape_are_not_cut() {
        for kind in ShapeKind::ALL {
            let shape = ShapeModel::new(kind, SIDES);
            for face in &shape.faces {
                let across = face.iter().map(|(_, image)| image.x);
                let (least, most) = across.fold((f32::MAX, f32::MIN), |(least, most), x| {
                    (least.min(x), most.max(x))
                });
                assert!(most - least <= 1.0 + 1e-5, "{kind:?} {face:?}");
            }
        }
    }
}
