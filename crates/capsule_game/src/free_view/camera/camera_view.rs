use capsule_model::scene::Framing;
use capsule_modelling::view::OrbitCamera;
use capsule_render::scene::{CameraView, Lens, LensShape};
use glam::{Vec2, Vec3};

/// How many times farther than what is looked at a camera without perspective is, so that nothing is behind it.
const FLAT_DISTANCE: f32 = 100.0;

/// The camera of the renderer that sees what a camera of the editor does on a part of a picture.
pub fn camera_view(camera: &OrbitCamera, framing: Framing) -> CameraView {
    let place = camera.place();
    // The lens is made for a picture of the original shape.
    let height = place.height / framing.spread.y;
    let distance = place.eye.distance(place.focus);
    if camera.is_flat {
        let size = Vec2::new(place.height * framing.aspect_ratio / framing.spread.x, height);
        let turn = camera.rotation();
        let corner = turn * Vec3::new(-size.x / 2.0, size.y / 2.0, 0.0);
        let focus = place.focus + corner;
        return CameraView {
            eye: focus + turn * Vec3::Z * distance * FLAT_DISTANCE,
            focus,
            roll: 0.0,
            lens: Lens {
                shape: LensShape::Flat { size },
                near: 0.0,
                far: distance * FLAT_DISTANCE * 2.0,
            },
        };
    }
    let [near, far] = place.depths;
    let half_angle = (height / 2.0 / distance).atan();
    CameraView {
        eye: place.eye,
        focus: place.focus,
        roll: 0.0,
        lens: Lens {
            shape: LensShape::Perspective {
                field_of_view: half_angle.to_degrees() * 2.0,
            },
            near,
            far,
        },
    }
}

#[cfg(test)]
mod tests {
    use capsule_model::scene::ScreenPart;
    use capsule_modelling::view::ViewSide;

    use super::*;

    /// Where a camera shows a place on a part of some shape.
    fn seen(camera: &OrbitCamera, aspect_ratio: f32, place: Vec3) -> Vec3 {
        let framing = Framing::alone(ScreenPart::WHOLE, aspect_ratio);
        let view = camera_view(camera, framing);
        (view.lens.projection(framing) * view.view()).project_point3(place)
    }

    #[test]
    fn a_flat_view_shows_as_much_as_the_other_one_at_the_focus() {
        for aspect_ratio in [0.7, 1.0, 2.0] {
            let mut camera = OrbitCamera::at(Vec3::new(3.0, 4.0, 5.0), 50.0);
            let top = camera.focus() + camera.rotation() * Vec3::Y * camera.place().height / 2.0;
            for _ in 0..2 {
                let seen = seen(&camera, aspect_ratio, top);
                assert!(seen.truncate().abs_diff_eq(Vec2::Y, 1e-3), "{seen}");
                camera.toggle_flat();
            }
        }
    }

    #[test]
    fn nothing_is_behind_a_flat_view() {
        let mut camera = OrbitCamera::at(Vec3::ZERO, 10.0);
        camera.look_from(ViewSide::Front);
        let depth = |z| seen(&camera, 1.0, Vec3::Z * z).z;
        assert!(depth(500.0) > depth(-500.0));
        assert!((0.0..=1.0).contains(&depth(500.0)) && (0.0..=1.0).contains(&depth(-500.0)));
    }
}
