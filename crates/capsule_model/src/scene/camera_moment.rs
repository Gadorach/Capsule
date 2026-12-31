use glam::{FloatExt, Vec3};

/// A camera at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraMoment {
    /// Place of the camera.
    pub eye: Vec3,
    /// Place the camera looks at.
    pub focus: Vec3,
    /// Turn around the axis of the view, in radians.
    pub roll: f32,
    /// Vertical field of view, in degrees.
    pub field_of_view: f32,
    /// Nearest distance drawn.
    pub near: f32,
    /// Farthest distance drawn.
    pub far: f32,
}

impl CameraMoment {
    /// The camera between this moment and the next one, `share` going from 0 to 1.
    #[must_use]
    pub fn towards(&self, next: &Self, share: f32) -> Self {
        Self {
            eye: self.eye.lerp(next.eye, share),
            focus: self.focus.lerp(next.focus, share),
            roll: self.roll.lerp(next.roll, share),
            field_of_view: self.field_of_view.lerp(next.field_of_view, share),
            ..*next
        }
    }
}
