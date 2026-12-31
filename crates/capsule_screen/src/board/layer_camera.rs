use std::sync::Arc;

use capsule_model::scene::{CameraMoment, Framing, SceneFile, ScreenPart};
use glam::{Mat4, Vec2, Vec3};

/// Width and height of the flat layers, in their own units.
pub const FLAT_SIZE: Vec2 = Vec2::new(640.0, 448.0);
/// Nearest and farthest distances every camera draws.
const REACH: [f32; 2] = [10.0, 40_000.0];

/// Where a layer is seen from.
#[derive(Debug, Clone, Default)]
pub enum LayerCamera {
    /// Straight ahead: places are counted from the upper left corner of the screen, X to the right and Y upwards.
    #[default]
    Flat,
    /// The camera of a scene.
    Scene {
        /// The scene.
        scene: Arc<SceneFile>,
        /// Position of the movement of the camera.
        animation: usize,
        /// Moment of the movement, in frames.
        frame: f32,
        /// Vertical field of view in degrees, or nothing for the one of the scene.
        field_of_view: Option<f32>,
        /// How far the camera is from its movement, what it looks at going with it.
        shift: Vec3,
    },
    /// A place chosen by the script.
    Free {
        /// Place of the camera.
        eye: Vec3,
        /// Place the camera looks at.
        focus: Vec3,
        /// Vertical field of view, in degrees.
        field_of_view: f32,
        /// Turn of the picture, in degrees.
        roll: f32,
    },
}

impl LayerCamera {
    /// The camera now, or nothing when the layer is flat.
    #[must_use]
    pub fn moment(&self) -> Option<CameraMoment> {
        let [near, far] = REACH;
        match self {
            Self::Flat => None,
            Self::Scene {
                scene,
                animation,
                frame,
                field_of_view,
                shift,
            } => {
                let moment = scene.camera.as_ref()?.moment(*animation, *frame);
                Some(CameraMoment {
                    eye: moment.eye + *shift,
                    focus: moment.focus + *shift,
                    field_of_view: field_of_view.unwrap_or(moment.field_of_view),
                    near,
                    far,
                    ..moment
                })
            }
            Self::Free {
                eye,
                focus,
                field_of_view,
                roll,
            } => Some(CameraMoment {
                eye: *eye,
                focus: *focus,
                roll: roll.to_radians(),
                field_of_view: *field_of_view,
                near,
                far,
            }),
        }
    }

    /// Length of the movement of the camera in frames, a still camera lasting no time.
    #[must_use]
    pub fn length(&self) -> f32 {
        let Self::Scene { scene, animation, .. } = self else {
            return 0.0;
        };
        let camera = scene.camera.as_ref();
        let movement = camera.and_then(|camera| camera.animations.get(*animation));
        movement.map_or(0.0, |movement| movement.length)
    }

    /// Where a flat layer shows a place of this layer, its depth going from 0 near the camera to 1 far away.
    ///
    /// Both layers are drawn on the same part of the screen.
    #[must_use]
    pub fn project(&self, place: Vec3, part: ScreenPart) -> Vec3 {
        let Some(moment) = self.moment() else {
            return place;
        };
        let view = glam::camera::rh::view::look_at_mat4(moment.eye, moment.focus, Vec3::Y);
        let lens = glam::camera::rh::proj::directx::perspective(
            moment.field_of_view.to_radians(),
            part.aspect_ratio(Framing::ORIGINAL_ASPECT_RATIO),
            moment.near,
            moment.far,
        );
        let seen = (lens * Mat4::from_rotation_z(moment.roll) * view).project_point3(place);
        let corner = Vec2::new(seen.x + 1.0, seen.y - 1.0) * FLAT_SIZE * part.size / 2.0;
        corner.extend(seen.z)
    }
}

#[cfg(test)]
mod tests {
    use capsule_model::scene::SceneCamera;

    use super::*;

    #[test]
    fn what_the_camera_looks_at_is_in_the_middle() {
        let camera = LayerCamera::Free {
            eye: Vec3::new(3.0, 4.0, 50.0),
            focus: Vec3::new(3.0, 4.0, 0.0),
            field_of_view: 40.0,
            roll: 0.0,
        };
        let middle = camera.project(Vec3::new(3.0, 4.0, 0.0), ScreenPart::WHOLE);
        assert!(middle.truncate().abs_diff_eq(Vec2::new(320.0, -224.0), 1e-3));
        let above = camera.project(Vec3::new(3.0, 9.0, 0.0), ScreenPart::WHOLE);
        assert!(above.y > middle.y);
        let half = ScreenPart::from([0.0, 0.5, 1.0, 0.5]);
        let middle = camera.project(Vec3::new(3.0, 4.0, 0.0), half);
        assert!(middle.truncate().abs_diff_eq(Vec2::new(320.0, -112.0), 1e-3));
    }

    #[test]
    fn the_camera_of_a_scene_can_be_somewhere_else() {
        let rest = CameraMoment {
            eye: Vec3::new(0.0, 10.0, 100.0),
            focus: Vec3::ZERO,
            roll: 0.0,
            field_of_view: 40.0,
            near: 1.0,
            far: 1000.0,
        };
        let scene = SceneFile {
            camera: Some(SceneCamera {
                rest,
                animations: Vec::new(),
            }),
            ..SceneFile::default()
        };
        let camera = LayerCamera::Scene {
            scene: Arc::new(scene),
            animation: 0,
            frame: 0.0,
            field_of_view: None,
            shift: Vec3::new(0.0, -20.0, -500.0),
        };
        let moment = camera.moment().expect("the scene has a camera");
        assert_eq!(moment.eye, Vec3::new(0.0, -10.0, -400.0));
        assert_eq!(moment.focus, Vec3::new(0.0, -20.0, -500.0));
    }

    #[test]
    fn a_camera_turned_over_shows_what_is_above_under_the_middle() {
        let camera = LayerCamera::Free {
            eye: Vec3::new(0.0, 0.0, 50.0),
            focus: Vec3::ZERO,
            field_of_view: 40.0,
            roll: 180.0,
        };
        let [above, middle] =
            [5.0, 0.0].map(|height| camera.project(Vec3::new(0.0, height, 0.0), ScreenPart::WHOLE));
        assert!(above.y < middle.y);
    }
}
