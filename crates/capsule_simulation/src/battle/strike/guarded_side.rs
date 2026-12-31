use capsule_content::definition::borg::combat::{Shape, Volume};
use glam::{Affine3A, Vec3};

use super::Approach;

/// The side that something flat guards: what comes from behind goes through it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct GuardedSide {
    /// A place in the middle of its thickness.
    middle: Vec3,
    /// The way it looks.
    way: Vec3,
    /// From its middle to its front when it is a disc, nothing when it is a wall.
    front: Option<f32>,
}

impl GuardedSide {
    /// The side a volume guards when `transform` is the one of its joint, unless it guards them all.
    pub(super) fn of(volume: &Volume, transform: &Affine3A) -> Option<Self> {
        let place = |offset: Vec3| transform.transform_point3(Vec3::from(volume.centre) + offset);
        match volume.shape {
            Shape::Cylinder { half_height, .. } => {
                let middle = place(Vec3::ZERO);
                let front = place(Vec3::Y * half_height) - middle;
                Some(Self {
                    middle,
                    way: front.normalize_or_zero(),
                    front: Some(front.length()),
                })
            }
            Shape::Quad { corners, .. } => {
                let [first, second, _, fourth] = corners.map(|corner| place(corner.into()));
                let way = (fourth - second).cross(first - fourth);
                Some(Self {
                    middle: first,
                    way: way.normalize_or_zero(),
                    front: None,
                })
            }
            Shape::Sphere { .. } | Shape::Capsule { .. } | Shape::Box { .. } => None,
        }
    }

    /// Whether it stops a hit that comes in some way.
    pub(super) fn stops(&self, approach: Approach) -> bool {
        let height = |place: Vec3| (place - self.middle).dot(self.way);
        match (approach, self.front) {
            (Approach::Standing { holder, .. }, Some(_)) => height(holder) >= 0.0,
            (Approach::Standing { place, .. }, None) => height(place) >= 0.0,
            (Approach::Going { start, radius }, Some(front)) => height(start) > front + radius,
            (Approach::Going { start, .. }, None) => height(start) >= 0.0,
            (Approach::Sweeping(way), _) => way.dot(self.way) < 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shape that looks at the X axis from ten units away from the centre.
    fn side(shape: Shape, way_of_shape: Vec3) -> Option<GuardedSide> {
        let volume = Volume {
            joint: None,
            centre: [0.0; 3],
            shape,
        };
        let turn = glam::Quat::from_rotation_arc(way_of_shape, Vec3::X);
        let transform = Affine3A::from_rotation_translation(turn, Vec3::X * 10.0);
        GuardedSide::of(&volume, &transform)
    }

    fn disc() -> GuardedSide {
        let shape = Shape::Cylinder {
            half_height: 15.0,
            radius: 70.0,
        };
        side(shape, Vec3::Y).expect("a disc guards a side")
    }

    fn wall() -> GuardedSide {
        let shape = Shape::Quad {
            corners: [
                [0.0, 300.0, 0.0],
                [-300.0, 0.0, 0.0],
                [300.0, 0.0, 0.0],
                [0.0, -300.0, 0.0],
            ],
            radius: 15.0,
        };
        side(shape, Vec3::Z).expect("a wall guards a side")
    }

    #[test]
    fn a_disc_stops_what_comes_at_its_front() {
        let going = |start: f32| Approach::Going {
            start: Vec3::X * start,
            radius: 20.0,
        };
        assert!(disc().stops(going(46.0)));
        assert!(!disc().stops(going(44.0)), "it starts in the disc");
        assert!(!disc().stops(going(-100.0)));
    }

    #[test]
    fn a_disc_stops_a_still_hit_when_the_one_that_strikes_is_before_it() {
        let standing = |place: f32, holder: f32| Approach::Standing {
            place: Vec3::X * place,
            holder: Vec3::X * holder,
        };
        assert!(disc().stops(standing(0.0, 11.0)));
        assert!(!disc().stops(standing(20.0, 9.0)));
        assert!(wall().stops(standing(11.0, 0.0)), "a wall only looks at the hit");
        assert!(!wall().stops(standing(9.0, 20.0)));
    }

    #[test]
    fn a_wall_stops_what_starts_before_it() {
        let going = |start: f32| Approach::Going {
            start: Vec3::X * start,
            radius: 20.0,
        };
        assert!(wall().stops(going(11.0)));
        assert!(!wall().stops(going(9.0)));
    }

    #[test]
    fn a_long_hit_has_to_go_against_what_guards() {
        for side in [disc(), wall()] {
            assert!(side.stops(Approach::Sweeping(Vec3::new(-1.0, 5.0, 0.0))));
            assert!(!side.stops(Approach::Sweeping(Vec3::new(1.0, 5.0, 0.0))));
            assert!(!side.stops(Approach::Sweeping(Vec3::Z)));
        }
    }

    #[test]
    fn what_is_round_guards_every_side() {
        assert_eq!(side(Shape::Sphere { radius: 50.0 }, Vec3::Y), None);
    }
}
