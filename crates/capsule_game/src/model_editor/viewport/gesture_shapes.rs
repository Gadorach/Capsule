use std::f32::consts::TAU;

use capsule_modelling::session::LiveGesture;
use capsule_modelling::view::OrbitCamera;
use capsule_render::overlay::{OverlayLayer, OverlayLine};
use glam::Vec3;

use super::overlay_colours::REACH;
use crate::free_view::gesture_axes;

const LINE_WIDTH: f32 = 1.5;
/// Sides of the circle that shows how far what is around follows.
const REACH_SIDES: u32 = 48;

/// The axes a gesture is kept to, and how far around it the rest follows.
pub(super) fn gesture_layer(live: &LiveGesture, camera: &OrbitCamera) -> OverlayLayer {
    let mut layer = gesture_axes(&live.gesture, camera);
    if let Some(reach) = live.reach {
        layer.lines.extend(circle(camera, live.gesture.pivot(), reach));
    }
    layer
}

/// A circle that faces the camera.
fn circle(camera: &OrbitCamera, centre: Vec3, radius: f32) -> impl Iterator<Item = OverlayLine> {
    let turn = camera.rotation();
    let place = move |side: u32| {
        let angle = TAU * side as f32 / REACH_SIDES as f32;
        centre + turn * Vec3::new(angle.cos(), angle.sin(), 0.0) * radius
    };
    (0..REACH_SIDES).map(move |side| OverlayLine::plain([place(side), place(side + 1)], REACH, LINE_WIDTH))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_circle_is_closed() {
        let lines: Vec<_> = circle(&OrbitCamera::default(), Vec3::X, 2.0).collect();
        let [first, last] = [lines[0].ends[0], lines[lines.len() - 1].ends[1]];
        assert!(first.abs_diff_eq(last, 1e-4));
        assert!(
            lines
                .iter()
                .all(|line| (line.ends[0].distance(Vec3::X) - 2.0).abs() < 1e-4)
        );
    }
}
