use capsule_model::scene::{CameraMoment, ScreenPart};
use capsule_render::scene::{CameraView, Lens, LensShape};
use capsule_screen::board::FLAT_SIZE;
use glam::Vec3;

/// Nearest and farthest distances a flat layer shows.
const FLAT_REACH: [f32; 2] = [10.0, 40_000.0];
/// Distance from which a flat layer is seen.
const FLAT_DISTANCE: f32 = 100.0;
/// Share of the height of the screen something can go through in one tick without being taken for a jump.
const FREE_SHARE: f32 = 0.035;

/// The view of a flat layer drawn on a part of the screen.
pub fn flat_view(part: ScreenPart) -> CameraView {
    let [near, far] = FLAT_REACH;
    CameraView {
        eye: Vec3::Z * FLAT_DISTANCE,
        focus: Vec3::ZERO,
        roll: 0.0,
        lens: Lens {
            shape: LensShape::Flat {
                size: FLAT_SIZE * part.size,
            },
            near,
            far,
        },
    }
}

/// The view of a layer with a camera.
pub fn seen_from(moment: &CameraMoment) -> CameraView {
    CameraView {
        eye: moment.eye,
        focus: moment.focus,
        roll: moment.roll,
        lens: Lens {
            shape: LensShape::Perspective {
                field_of_view: moment.field_of_view,
            },
            near: moment.near,
            far: moment.far,
        },
    }
}

/// Longest step at a place that is always a movement, the layer being flat without any camera.
pub(super) fn free_step(camera: Option<&CameraMoment>, place: Vec3) -> f32 {
    let height = camera.map_or(FLAT_SIZE.y, |camera| {
        let half = (camera.field_of_view.to_radians() / 2.0).tan();
        camera.eye.distance(place) * half * 2.0
    });
    height * FREE_SHARE
}
