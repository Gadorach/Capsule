use capsule_content::definition::borg::combat::Volume;
use glam::{Affine3A, Vec3};

use super::{FlatSide, Foot};

/// How far under or over the centre of a foot a platform can be to hold it.
const LONGEST_HOLD: f32 = 100.0;

/// Something the units can stand on.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StandingPlatform {
    sides: Vec<FlatSide>,
    /// How far it has risen since the last tick.
    rise: f32,
}

impl StandingPlatform {
    /// Places a platform, `placement` being the transform of what carries it and `scale` its size.
    pub(crate) fn new(volume: &Volume, placement: &Affine3A, scale: f32) -> Self {
        let centre = Affine3A::from_translation(volume.centre.into());
        Self {
            sides: FlatSide::of(&volume.shape, &(*placement * centre), scale),
            rise: 0.0,
        }
    }

    /// The same one, which has risen since the last tick.
    pub(crate) fn risen(self, rise: f32) -> Self {
        Self {
            rise: rise.max(0.0),
            ..self
        }
    }

    /// The highest point in the middle of its sides, if it has any.
    pub(crate) fn middle(&self) -> Option<Vec3> {
        let middles = self.sides.iter().map(FlatSide::origin);
        middles.max_by(|first, second| first.y.total_cmp(&second.y))
    }

    /// Its height, if it is there at a place.
    pub(crate) fn height_at(&self, x: f32, z: f32) -> Option<f32> {
        let heights = self.sides.iter().filter_map(|side| side.height_at(x, z));
        heights.max_by(f32::total_cmp)
    }

    /// Direction its top faces, if it is there at a place.
    pub(crate) fn normal_at(&self, x: f32, z: f32) -> Option<Vec3> {
        let tops = self
            .sides
            .iter()
            .filter_map(|side| Some((side.height_at(x, z)?, side.normal())));
        let highest = tops.max_by(|(first, _), (second, _)| first.total_cmp(second));
        highest.map(|(_, normal)| normal)
    }

    /// Its height, if it holds feet that were at some height a tick ago.
    ///
    /// What rises takes along what stands on it.
    pub(crate) fn height_under(&self, x: f32, z: f32, feet: f32) -> Option<f32> {
        self.height_at(x, z).filter(|height| *height <= feet + self.rise)
    }

    /// Its height, if it holds a foot that has just gone through it from above or whose centre is just over it.
    ///
    /// It keeps the one it was already holding as long as it touches it.
    pub(crate) fn height_holding(&self, foot: &Foot, was_held: bool) -> Option<f32> {
        let height = self.height_at(foot.centre.x, foot.centre.z)?;
        let over = foot.centre.y - height;
        let was_over = foot.before.y - (height - self.rise);
        let is_held = was_held || over >= 0.0 || was_over >= foot.radius;
        (over <= foot.radius && Self::holds_from(over) && is_held).then_some(height)
    }

    /// Whether it can hold a foot whose centre is some way over it, or under it when that is negative.
    pub(crate) fn holds_from(over: f32) -> bool {
        over.abs() <= LONGEST_HOLD
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::borg::combat::Shape;

    use super::*;

    #[test]
    fn a_platform_holds_the_foot_that_lands_on_it() {
        let volume = Volume {
            joint: None,
            centre: [0.0, 90.0, 0.0],
            shape: Shape::Cylinder {
                half_height: 10.0,
                radius: 50.0,
            },
        };
        let platform = StandingPlatform::new(&volume, &Affine3A::IDENTITY, 1.0);
        let foot = |before: f32, now: f32| Foot {
            centre: Vec3::new(20.0, now, 0.0),
            before: Vec3::new(20.0, before, 0.0),
            radius: 5.0,
        };
        // It is just over it, or has gone through it.
        assert_eq!(platform.height_holding(&foot(130.0, 104.0), false), Some(100.0));
        assert_eq!(platform.height_holding(&foot(130.0, 60.0), false), Some(100.0));
        assert_eq!(platform.height_holding(&foot(130.0, 106.0), false), None);
        // It comes from under it.
        assert_eq!(platform.height_holding(&foot(40.0, 60.0), false), None);
        assert_eq!(platform.height_holding(&foot(40.0, 60.0), true), Some(100.0));
        assert_eq!(platform.height_holding(&foot(130.0, -10.0), true), None);
    }
}
