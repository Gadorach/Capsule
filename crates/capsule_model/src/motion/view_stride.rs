use glam::Vec3;

use super::Stride;

/// Share of the distance between a camera and what it looks at that both can go through in one tick without being
/// taken for a cut.
const FREE_SHARE: f32 = 0.05;

/// How far a camera and what it looks at have gone in the last tick, which tells a movement from a cut.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ViewStride {
    eye: Stride,
    focus: Stride,
}

impl ViewStride {
    /// The next movement, between two places of the camera and of what it looks at.
    #[must_use]
    pub fn next(self, before: [Vec3; 2], now: [Vec3; 2]) -> Self {
        let [eye, focus] = now;
        let free = eye.distance(focus) * FREE_SHARE;
        Self {
            eye: self.eye.next(eye - before[0], free),
            focus: self.focus.next(focus - before[1], free),
        }
    }

    /// Whether nothing was between the view before the last tick and the one after it.
    #[must_use]
    pub const fn is_cut(self) -> bool {
        self.eye.is_jump() || self.focus.is_jump()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EYE: Vec3 = Vec3::new(0.0, 0.0, 200.0);

    #[test]
    fn a_camera_that_looks_elsewhere_at_once_cuts() {
        let stride = ViewStride::default();
        assert!(!stride.next([EYE, Vec3::ZERO], [EYE + Vec3::X, Vec3::X]).is_cut());
        assert!(stride.next([EYE, Vec3::ZERO], [EYE, Vec3::X * 50.0]).is_cut());
        assert!(stride.next([EYE, Vec3::ZERO], [-EYE, Vec3::ZERO]).is_cut());
    }
}
