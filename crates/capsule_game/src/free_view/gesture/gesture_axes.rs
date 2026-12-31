use capsule_modelling::transform::{GestureConstraint, TransformGesture};
use capsule_modelling::view::OrbitCamera;
use capsule_render::overlay::{OverlayDepth, OverlayLayer, OverlayLine};
use glam::Vec3;

use crate::free_view::AXIS_COLOURS;

const LINE_WIDTH: f32 = 1.5;
/// How far the line of an axis goes, as a share of the distance to the camera, which it never goes past.
const AXIS_REACH: f32 = 0.9;

/// The axes a gesture is kept to.
pub fn gesture_axes(gesture: &TransformGesture, camera: &OrbitCamera) -> OverlayLayer {
    let pivot = gesture.pivot();
    let mut layer = OverlayLayer::new(OverlayDepth::Seen);
    if gesture.constraint != GestureConstraint::Free {
        let length = camera.place().eye.distance(pivot) * AXIS_REACH;
        let axes = (0..Vec3::AXES.len()).filter(|axis| gesture.constraint.allows(*axis));
        layer.lines.extend(axes.map(|axis| {
            let step = gesture.axes * Vec3::AXES[axis] * length;
            OverlayLine::plain([pivot - step, pivot + step], AXIS_COLOURS[axis], LINE_WIDTH)
        }));
    }
    layer
}

#[cfg(test)]
mod tests {
    use capsule_modelling::transform::GestureKind;
    use glam::Vec2;

    use super::*;

    #[test]
    fn a_gesture_shows_the_axes_it_is_kept_to() {
        let camera = OrbitCamera::at(Vec3::ZERO, 10.0);
        let mut gesture = TransformGesture::new(GestureKind::Move, Vec3::ZERO, Vec2::ZERO);
        let lines = |gesture: &TransformGesture| gesture_axes(gesture, &camera).lines.len();
        assert_eq!(lines(&gesture), 0);
        gesture.constrain(GestureConstraint::Axis(1));
        assert_eq!(lines(&gesture), 1);
        gesture.constrain(GestureConstraint::Plane(1));
        assert_eq!(lines(&gesture), 2);
    }
}
