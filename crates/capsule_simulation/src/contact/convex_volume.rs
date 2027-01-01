use std::f32::consts::TAU;

use capsule_content::definition::borg::combat::{Shape, Volume};
use glam::{Affine3A, Vec3};
use parry3d::math::{Pose, Vector};
use parry3d::query::gjk::{self, CsoPoint, GJKResult, VoronoiSimplex};
use parry3d::query::{Ray, RayCast};
use parry3d::shape::{SupportMap, Triangle};
use smallvec::{SmallVec, smallvec};

use super::volume_kind::VolumeKind;

/// Size the volumes are compared at: the search for the nearest points is only reliable for small numbers.
const SEARCH_SCALE: f32 = 0.01;
const BOX_SIDES: [f32; 2] = [-1.0, 1.0];
/// Corners each flat side of a cylinder is given.
const CYLINDER_CORNERS: u16 = 16;

/// Everything near the smallest convex solid that contains some points.
#[derive(Debug, Clone, PartialEq)]
pub struct ConvexVolume {
    // A swept bullet needs two points, a swept capsule four. Larger
    // scenery shapes can still spill to the heap.
    points: SmallVec<[Vec3; 4]>,
    radius: f32,
    kind: VolumeKind,
}

impl ConvexVolume {
    /// Places a volume in the world, `transform` being the one of its joint and `scale` the size of the unit.
    #[must_use]
    pub fn new(volume: &Volume, transform: &Affine3A, scale: f32) -> Self {
        let centre = Vec3::from(volume.centre);
        let (mut points, radius): (SmallVec<[Vec3; 4]>, _) = match volume.shape {
            Shape::Sphere { radius } => (smallvec![Vec3::ZERO], radius),
            Shape::Capsule { half_length, radius } => {
                let half = Vec3::from(half_length);
                (smallvec![-half, half], radius)
            }
            Shape::Box { half_size } => {
                let half = Vec3::from(half_size);
                let corners = BOX_SIDES.iter().flat_map(|&x| {
                    BOX_SIDES
                        .iter()
                        .flat_map(move |&y| BOX_SIDES.iter().map(move |&z| Vec3::new(x, y, z)))
                });
                (corners.map(|corner| corner * half).collect(), 0.0)
            }
            Shape::Cylinder { half_height, radius } => {
                let corners = (0..CYLINDER_CORNERS).flat_map(|corner| {
                    let angle = TAU * corner as f32 / CYLINDER_CORNERS as f32;
                    let side = Vec3::new(libm::cosf(angle), 0.0, libm::sinf(angle)) * radius;
                    BOX_SIDES.map(|end| side + Vec3::Y * half_height * end)
                });
                (corners.collect(), 0.0)
            }
            Shape::Quad { corners, radius } => (SmallVec::from_buf(corners.map(Vec3::from)), radius),
        };
        for point in &mut points {
            *point = transform.transform_point3(centre + *point);
        }
        Self {
            points,
            radius: radius * scale,
            kind: VolumeKind::of(&volume.shape),
        }
    }

    /// A straight line without any thickness.
    #[must_use]
    pub fn segment(from: Vec3, to: Vec3) -> Self {
        Self {
            points: smallvec![from, to],
            radius: 0.0,
            kind: VolumeKind::Round,
        }
    }

    /// A place without any size.
    #[must_use]
    pub fn point(place: Vec3) -> Self {
        Self {
            points: smallvec![place],
            radius: 0.0,
            kind: VolumeKind::Round,
        }
    }

    /// Axis-aligned bounds including the rounded surface. Static scenery can
    /// cache these to reject distant camera rays before a contact query.
    #[must_use]
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut low = self.start();
        let mut high = low;
        for &point in &self.points {
            low = low.min(point);
            high = high.max(point);
        }
        let margin = Vec3::splat(self.radius);
        (low - margin, high + margin)
    }

    /// Distance from its solid to its surface.
    pub(crate) const fn radius(&self) -> f32 {
        self.radius
    }

    /// The first of its corners or ends, which is the centre of a sphere.
    pub(crate) fn start(&self) -> Vec3 {
        self.points.first().copied().unwrap_or_default()
    }

    /// Its centre and its radius, when it is a sphere.
    pub(crate) fn sphere(&self) -> Option<(Vec3, f32)> {
        match self.points[..] {
            [centre] => Some((centre, self.radius)),
            _ => None,
        }
    }

    /// Everything the volume went through since it was `previous`.
    pub(crate) fn swept(&self, previous: &Self) -> Self {
        Self {
            points: previous.points.iter().chain(&self.points).copied().collect(),
            radius: self.radius.max(previous.radius),
            kind: self.kind,
        }
    }

    /// Moves the volume.
    pub(crate) fn shift(&mut self, movement: Vec3) {
        for point in &mut self.points {
            *point += movement;
        }
    }

    /// The middle of the volume.
    pub(crate) fn centre(&self) -> Vec3 {
        self.points.iter().sum::<Vec3>() / self.points.len().max(1) as f32
    }

    /// Where the volume strikes another one, if they meet and their kinds let them.
    ///
    /// It is on the surface of the one that is struck, but a flat volume strikes with its own surface.
    /// So does a sphere when it strikes something long.
    #[must_use]
    pub fn contact(&self, other: &Self) -> Option<Vec3> {
        if !self.kind.meets(other.kind) {
            return None;
        }
        let gap = self.gap(other)?;
        let shows_itself = match (&self.points[..], &other.points[..]) {
            ([_], [_, _]) => true,
            ([_] | [_, _], _) => false,
            _ => true,
        };
        Some(self.crossing(other).unwrap_or_else(|| match gap {
            Gap::Between(from, to) if shows_itself => from + (to - from).normalize_or_zero() * self.radius,
            Gap::Between(from, to) => to + (from - to).normalize_or_zero() * other.radius,
            Gap::Crossed if self.points.len() == 1 => self.centre(),
            Gap::Crossed => self.centre().midpoint(other.centre()),
        }))
    }

    /// Where a line goes through the surface of a sphere or of something flat, when they are the two volumes.
    fn crossing(&self, other: &Self) -> Option<Vec3> {
        match (&self.points[..], &other.points[..]) {
            (&[from, to], &[centre]) => cross_sphere(from, to, (centre, other.radius)),
            (&[centre], &[from, to]) => cross_sphere(from, to, (centre, self.radius)),
            (&[first, second, third, fourth], &[from, to]) => {
                let sides = [[first, second, third], [fourth, third, second]];
                let mut places = sides.iter().filter_map(|side| cross_triangle(from, to, side));
                let (place, way) = places.next()?;
                Some(place + way * self.radius)
            }
            _ => None,
        }
    }

    /// The shortest movement of the other volume that ends the contact, if they touch and their kinds push each other.
    pub(crate) fn part(&self, other: &Self) -> Option<Vec3> {
        if self.kind.pushes(other.kind) {
            self.push(other)
        } else {
            None
        }
    }

    /// The shortest movement of the other volume that ends the contact, if they touch.
    pub(crate) fn push(&self, other: &Self) -> Option<Vec3> {
        let reach = self.radius + other.radius;
        let (way, distance) = match self.gap(other)? {
            Gap::Between(from, to) if from != to => (to - from, from.distance(to)),
            Gap::Between(..) | Gap::Crossed => (other.centre() - self.centre(), 0.0),
        };
        Some(way.normalize_or(Vec3::X) * (reach - distance))
    }

    /// Where a straight line first goes into the volume, if it does.
    pub(crate) fn entry(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        let volume = SupportPoints {
            radius: self.radius * SEARCH_SCALE,
            ..self.support(from)
        };
        let way = Vector::from_array(((to - from) * SEARCH_SCALE).to_array());
        let line = Ray::new(Vector::ZERO, way);
        let (share, _) = gjk::cast_local_ray(&volume, &mut VoronoiSimplex::new(), &line, 1.0)?;
        Some(from.lerp(to, share))
    }

    /// What separates the solids of two volumes that touch.
    fn gap(&self, other: &Self) -> Option<Gap> {
        let origin = self.centre();
        let reach = self.radius + other.radius;
        let target = other.centre();
        if origin.distance(target) > reach + self.extent(origin) + other.extent(target) {
            return None;
        }
        let (first, second) = (self.support(origin), other.support(origin));
        let mut simplex = VoronoiSimplex::new();
        let start = CsoPoint::from_shapes(&Pose::IDENTITY, &first, &second, Vector::X);
        simplex.reset(start);
        let nearest = gjk::closest_points(&Pose::IDENTITY, &first, &second, f32::MAX, true, &mut simplex);
        match nearest {
            GJKResult::ClosestPoints(from, to, _) => {
                let place = |point: Vector| Vec3::from(point.to_array()) / SEARCH_SCALE + origin;
                let (from, to) = (place(from), place(to));
                (from.distance(to) <= reach).then_some(Gap::Between(from, to))
            }
            GJKResult::Intersection => Some(Gap::Crossed),
            GJKResult::Proximity(_) | GJKResult::NoIntersection(_) => None,
        }
    }

    /// Distance from the middle of the volume to the farthest point of its solid.
    fn extent(&self, centre: Vec3) -> f32 {
        if self.points.len() <= 1 {
            return 0.0;
        }
        let distances = self.points.iter().map(|point| point.distance(centre));
        distances.fold(0.0, f32::max)
    }

    fn support(&self, origin: Vec3) -> SupportPoints {
        let points = self.points.iter();
        SupportPoints {
            points: points
                .map(|point| Vector::from_array(((point - origin) * SEARCH_SCALE).to_array()))
                .collect(),
            radius: 0.0,
        }
    }
}

/// What separates two solids.
enum Gap {
    /// Their nearest points.
    Between(Vec3, Vec3),
    /// Nothing: they go through each other.
    Crossed,
}

/// Where a line goes through the surface of a sphere, when only one of its ends is in the sphere.
fn cross_sphere(from: Vec3, to: Vec3, (centre, radius): (Vec3, f32)) -> Option<Vec3> {
    let starts_inside = from.distance(centre) < radius;
    if starts_inside == (to.distance(centre) < radius) {
        return None;
    }
    let (way, start) = (to - from, from - centre);
    let (length, slope) = (way.length_squared(), way.dot(start));
    let depth = libm::fmaf(radius, radius, -start.length_squared());
    let root = libm::fmaf(slope, slope, length * depth).max(0.0).sqrt();
    let share = (if starts_inside { root } else { -root } - slope) / length;
    Some(from + way * share)
}

/// Where a line goes through a triangle, and the direction of the side of the triangle it comes from.
fn cross_triangle(from: Vec3, to: Vec3, corners: &[Vec3; 3]) -> Option<(Vec3, Vec3)> {
    let near = |place: Vec3| Vector::from_array(((place - from) * SEARCH_SCALE).to_array());
    let [first, second, third] = corners.map(near);
    let line = Ray::new(Vector::ZERO, near(to));
    let hit = Triangle::new(first, second, third).cast_local_ray_and_get_normal(&line, 1.0, true)?;
    let way = Vec3::from(hit.normal.to_array());
    let way = if way.dot(to - from) > 0.0 { -way } else { way };
    Some((from.lerp(to, hit.time_of_impact), way))
}

/// Everything near the points of a volume, as the searches want it.
struct SupportPoints {
    points: SmallVec<[Vector; 4]>,
    radius: f32,
}

impl SupportMap for SupportPoints {
    fn local_support_point(&self, direction: Vector) -> Vector {
        let farthest = self
            .points
            .iter()
            .max_by(|first, second| first.dot(direction).total_cmp(&second.dot(direction)));
        let farthest = farthest.copied().unwrap_or(Vector::ZERO);
        farthest + direction.normalize_or_zero() * self.radius
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(shape: Shape, place: Vec3) -> ConvexVolume {
        let volume = Volume {
            joint: None,
            centre: [0.0; 3],
            shape,
        };
        ConvexVolume::new(&volume, &Affine3A::from_translation(place), 1.0)
    }

    fn sphere(radius: f32, place: Vec3) -> ConvexVolume {
        volume(Shape::Sphere { radius }, place)
    }

    /// Something long along the axis X.
    fn rod(half_length: f32, radius: f32, place: Vec3) -> ConvexVolume {
        let half_length = [half_length, 0.0, 0.0];
        volume(Shape::Capsule { half_length, radius }, place)
    }

    #[track_caller]
    fn assert_strikes_at(striker: &ConvexVolume, struck: &ConvexVolume, place: Vec3) {
        let contact = striker.contact(struck).expect("a contact");
        assert!(contact.abs_diff_eq(place, 0.1), "{contact} instead of {place}");
    }

    #[test]
    fn a_strike_is_on_the_surface_of_what_it_strikes() {
        let (first, second) = (sphere(30.0, Vec3::ZERO), sphere(10.0, Vec3::X * 25.0));
        assert_strikes_at(&first, &second, Vec3::X * 15.0);
        assert_strikes_at(&second, &first, Vec3::X * 30.0);
        let beside = rod(100.0, 20.0, Vec3::Y * 25.0);
        assert_strikes_at(&beside, &second, Vec3::new(25.0, 10.0, 0.0));
    }

    #[test]
    fn a_sphere_strikes_something_long_with_its_own_surface() {
        let rod = rod(100.0, 20.0, Vec3::ZERO);
        assert_strikes_at(&sphere(10.0, Vec3::Y * 25.0), &rod, Vec3::Y * 15.0);
    }

    #[test]
    fn a_line_that_ends_in_a_sphere_strikes_where_it_goes_in() {
        let (round, rod) = (sphere(30.0, Vec3::ZERO), rod(50.0, 5.0, Vec3::X * 60.0));
        assert_strikes_at(&rod, &round, Vec3::X * 30.0);
        assert_strikes_at(&round, &rod, Vec3::X * 30.0);
    }

    #[test]
    fn a_wall_strikes_what_goes_through_it_on_the_side_it_comes_from() {
        let corners = [
            [0.0, -50.0, -50.0],
            [0.0, 50.0, -50.0],
            [0.0, -50.0, 50.0],
            [0.0, 50.0, 50.0],
        ];
        let wall = volume(
            Shape::Quad {
                corners,
                radius: 10.0,
            },
            Vec3::ZERO,
        );
        let place = Vec3::new(20.0, 15.0, 15.0);
        assert_strikes_at(&wall, &rod(60.0, 5.0, place), place.with_x(-10.0));
    }

    #[test]
    fn two_spheres_meet_between_their_centres() {
        let far = Vec3::new(5000.0, 10.0, -3000.0);
        let first = sphere(30.0, far);
        let contact = first
            .contact(&sphere(10.0, far + Vec3::X * 40.0))
            .expect("a contact");
        assert!(contact.abs_diff_eq(far + Vec3::X * 30.0, 0.1), "{contact}");
        assert_eq!(first.contact(&sphere(10.0, far + Vec3::X * 41.0)), None);
    }

    #[test]
    fn a_push_ends_the_contact() {
        let first = sphere(30.0, Vec3::ZERO);
        let push = first.push(&sphere(10.0, Vec3::X * 25.0)).expect("a contact");
        assert!(push.abs_diff_eq(Vec3::X * 15.0, 0.1), "{push}");
        assert_eq!(first.push(&sphere(10.0, Vec3::X * 41.0)), None);
        let push = first.push(&sphere(10.0, Vec3::ZERO)).expect("a contact");
        assert!((push.length() - 40.0).abs() < 0.1, "{push}");
    }

    #[test]
    fn a_fast_volume_touches_what_it_goes_through() {
        let start = sphere(5.0, Vec3::X * -500.0);
        let end = sphere(5.0, Vec3::X * 500.0);
        let body = sphere(20.0, Vec3::Y * 24.0);
        assert_eq!(end.contact(&body), None);
        assert!(end.swept(&start).contact(&body).is_some());
    }

    #[test]
    fn every_shape_has_a_surface() {
        let capsule = Shape::Capsule {
            half_length: [0.0, 100.0, 0.0],
            radius: 10.0,
        };
        let quad = Shape::Quad {
            corners: [
                [-50.0, 0.0, -50.0],
                [50.0, 0.0, -50.0],
                [50.0, 0.0, 50.0],
                [-50.0, 0.0, 50.0],
            ],
            radius: 10.0,
        };
        let cube = Shape::Box {
            half_size: [50.0, 50.0, 50.0],
        };
        let cylinder = Shape::Cylinder {
            half_height: 10.0,
            radius: 50.0,
        };
        for (shape, touching, beyond) in [
            (cylinder, Vec3::new(54.0, 5.0, 0.0), Vec3::new(56.0, 5.0, 0.0)),
            (capsule, Vec3::Y * 114.0, Vec3::Y * 116.0),
            (quad, Vec3::new(20.0, 14.0, 20.0), Vec3::new(20.0, 16.0, 20.0)),
            (cube, Vec3::new(54.0, 20.0, 0.0), Vec3::new(56.0, 20.0, 0.0)),
        ] {
            let volume = volume(shape, Vec3::ZERO);
            assert!(volume.contact(&sphere(5.0, touching)).is_some(), "{shape:?}");
            assert!(volume.contact(&sphere(5.0, beyond)).is_none(), "{shape:?}");
        }
    }

    #[test]
    fn a_line_touches_what_it_goes_through() {
        let line = ConvexVolume::segment(Vec3::X * -500.0, Vec3::X * 500.0);
        assert!(sphere(20.0, Vec3::Y * 19.0).contact(&line).is_some());
        assert!(sphere(20.0, Vec3::Y * 21.0).contact(&line).is_none());
        assert!(sphere(20.0, Vec3::X * 530.0).contact(&line).is_none());
    }

    #[test]
    fn a_line_goes_into_the_nearest_side() {
        let far = Vec3::new(5000.0, 10.0, -3000.0);
        let cube = Shape::Box {
            half_size: [50.0, 50.0, 50.0],
        };
        for (volume, side) in [(volume(cube, far), 50.0), (sphere(30.0, far), 30.0)] {
            let entry = volume.entry(far - Vec3::X * 80.0, far).expect("an entry");
            assert!(entry.abs_diff_eq(far - Vec3::X * side, 0.1), "{entry}");
            assert_eq!(volume.entry(far - Vec3::X * 160.0, far - Vec3::X * 80.0), None);
            assert_eq!(
                volume.entry(far + Vec3::Y * 60.0, far + Vec3::new(80.0, 60.0, 0.0)),
                None
            );
        }
    }

    #[test]
    fn overlapping_solids_touch_unless_both_are_hard() {
        let cube = Shape::Box {
            half_size: [50.0, 50.0, 50.0],
        };
        let capsule = Shape::Capsule {
            half_length: [0.0, 10.0, 0.0],
            radius: 5.0,
        };
        let first = volume(cube, Vec3::ZERO);
        let (second, round) = (volume(cube, Vec3::X * 10.0), volume(capsule, Vec3::X * 10.0));
        assert!(first.contact(&round).is_some() && first.part(&round).is_some());
        assert!(first.contact(&second).is_none() && first.part(&second).is_none());
        assert!(first.push(&second).is_some());
    }
}
