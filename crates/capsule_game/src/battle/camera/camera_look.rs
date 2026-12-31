use capsule_model::motion::ViewStride;
use capsule_render::scene::{CameraView, Lens};
use glam::Vec3;

/// Where a camera is, and what it looks at.
#[derive(Debug, Clone, PartialEq)]
pub struct CameraLook {
    /// Place of the camera.
    pub eye: Vec3,
    /// Place the camera looks at.
    pub focus: Vec3,
    /// Movement of the camera in the last tick.
    stride: ViewStride,
}

impl CameraLook {
    /// A camera that has just been put somewhere.
    pub fn new(eye: Vec3, focus: Vec3) -> Self {
        Self {
            eye,
            focus,
            stride: ViewStride::default(),
        }
    }

    /// The same camera, having come from another look in the last tick.
    pub fn from(self, before: &Self) -> Self {
        let stride = before
            .stride
            .next([before.eye, before.focus], [self.eye, self.focus]);
        Self { stride, ..self }
    }

    /// The camera between this moment and the next one, `share` going from 0 to 1.
    pub fn towards(&self, next: &Self, share: f32, lens: Lens) -> CameraView {
        let share = if next.stride.is_cut() { 1.0 } else { share };
        CameraView {
            eye: self.eye.lerp(next.eye, share),
            focus: self.focus.lerp(next.focus, share),
            roll: 0.0,
            lens,
        }
    }
}

#[cfg(test)]
mod tests {
    use capsule_render::scene::LensShape;

    use super::*;

    fn look(eye: Vec3) -> CameraLook {
        CameraLook::new(eye, Vec3::ZERO)
    }

    fn half_way(from: &CameraLook, to: &CameraLook) -> Vec3 {
        let lens = Lens {
            shape: LensShape::Perspective { field_of_view: 45.0 },
            near: 1.0,
            far: 10.0,
        };
        from.towards(to, 0.5, lens).eye
    }

    #[test]
    fn half_way_is_in_the_middle() {
        let (from, to) = (look(Vec3::ZERO), look(Vec3::X * 4.0));
        assert_eq!(half_way(&from, &to), Vec3::X * 2.0);
    }

    #[test]
    fn a_camera_that_cuts_is_there_at_once() {
        let from = look(Vec3::X);
        let to = look(Vec3::X * 1000.0).from(&from);
        assert_eq!(half_way(&from, &to), to.eye);
    }
}
