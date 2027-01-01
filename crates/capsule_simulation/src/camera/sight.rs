use capsule_content::definition::borg::BorgCamera;
use glam::{Vec2, Vec3};

/// Distance from the eye of the plane the place of a point is measured on.
///
/// A point behind the eye is taken as if it were on that plane, which puts it far to its side.
const PLANE_DISTANCE: f32 = 0.2;

/// What the follow camera sees from where it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Sight {
    eye: Vec3,
    right: Vec3,
    up: Vec3,
    ahead: Vec3,
}

impl Sight {
    /// What an eye that looks at a place sees.
    pub(super) fn new(eye: Vec3, focus: Vec3) -> Self {
        let ahead = (focus - eye).normalize_or(Vec3::Z);
        let right = ahead.cross(Vec3::Y).normalize_or(Vec3::X);
        Self {
            eye,
            right,
            up: right.cross(ahead),
            ahead,
        }
    }

    /// The point, at a distance ahead, that has to come to the middle of the view for a target to be well placed.
    ///
    /// The target can stay higher than the middle, between the two limits of the borg.
    pub(super) fn point_to_face(&self, target: Vec3, borg: &BorgCamera, distance: f32) -> Vec3 {
        let place = self.place(target);
        let height = |angle: f32| angle.to_radians().tan() * PLANE_DISTANCE;
        let excess = place.y
            - place
                .y
                .max(height(borg.lowest_target))
                .min(height(borg.highest_target));
        let aside = (self.right * place.x + self.up * excess) / PLANE_DISTANCE;
        self.eye + (self.ahead + aside) * distance
    }

    /// Place of a point on the plane, to the right and above the middle.
    fn place(&self, point: Vec3) -> Vec2 {
        let way = point - self.eye;
        let place = Vec2::new(way.dot(self.right), way.dot(self.up));
        let depth = way.dot(self.ahead);
        if depth > 0.0 {
            place * PLANE_DISTANCE / depth
        } else {
            place
        }
    }
}
