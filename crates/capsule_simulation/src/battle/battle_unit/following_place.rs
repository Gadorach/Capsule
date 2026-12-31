use capsule_content::definition::borg::part::FollowingPart;
use glam::{Affine3A, Mat3A, Quat, Vec3};

/// Where a part that floats after a body is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct FollowingPlace {
    /// Place it goes to.
    pub(super) goal: Vec3,
    /// Where it is, but for the way it sways.
    position: Vec3,
    /// Direction it faces, in degrees.
    heading: f32,
    /// Moment of the wave it sways in, in degrees.
    swayed: f32,
}

impl FollowingPlace {
    /// A part that starts at its place.
    pub(super) const fn new(goal: Vec3, heading: f32) -> Self {
        Self {
            goal,
            position: goal,
            heading,
            swayed: 0.0,
        }
    }

    /// Lets a tick pass.
    pub(super) fn follow(&mut self, part: &FollowingPart, goal: Vec3) {
        self.goal = goal;
        self.position = self.position.lerp(goal, part.share);
        self.heading += part.turning.unwrap_or_default();
        self.swayed += part.sway_step;
    }

    /// The axes of the part in the world, given the ones of the body.
    pub(super) fn axes(&self, part: &FollowingPart, body: &Affine3A) -> Affine3A {
        let size = body.matrix3.x_axis.length();
        let turned = Mat3A::from_quat(Quat::from_rotation_y(self.heading.to_radians()));
        let sway = Vec3::Y * part.sway * size * libm::sinf(self.swayed.to_radians());
        Affine3A {
            matrix3: part.turning.map_or(body.matrix3, |_| turned * size),
            translation: (self.position + sway).into(),
        }
    }
}
