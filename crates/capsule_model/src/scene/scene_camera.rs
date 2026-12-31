use capsule_disc::bytes::OutOfBounds;
use glam::Vec3;

use super::{CameraAnimation, CameraMoment};
use crate::DecodeError;
use crate::hsd::Archive;

const SCENE_CAMERA: usize = 0x04;
const SET_ANIMATIONS: usize = 0x04;
const CAMERA_EYE: usize = 0x18;
const CAMERA_FOCUS: usize = 0x1c;
const CAMERA_ROLL: usize = 0x20;
const CAMERA_NEAR: usize = 0x28;
const CAMERA_FAR: usize = 0x2c;
const CAMERA_FIELD_OF_VIEW: usize = 0x30;
const PLACE_POSITION: usize = 0x04;

/// The camera of a scene and its movements.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneCamera {
    /// The camera when it does not move.
    pub rest: CameraMoment,
    /// Movements.
    pub animations: Vec<CameraAnimation>,
}

impl SceneCamera {
    /// Reads the camera of the scene stored at `scene`, if it has one.
    pub(super) fn read(archive: &Archive, scene: usize) -> Result<Option<Self>, DecodeError> {
        let Some(set) = archive.pointer(scene + SCENE_CAMERA) else {
            return Ok(None);
        };
        let Some(camera) = archive.pointer(set) else {
            return Ok(None);
        };
        let data = archive.data();
        let place = |field: usize| -> Result<Vec3, OutOfBounds> {
            match archive.pointer(camera + field) {
                Some(place) => data.vector3(place + PLACE_POSITION).map(Vec3::from_array),
                None => Ok(Vec3::ZERO),
            }
        };
        let animations = archive.pointer(set + SET_ANIMATIONS).into_iter();
        Ok(Some(Self {
            rest: CameraMoment {
                eye: place(CAMERA_EYE)?,
                focus: place(CAMERA_FOCUS)?,
                roll: data.f32(camera + CAMERA_ROLL)?,
                field_of_view: data.f32(camera + CAMERA_FIELD_OF_VIEW)?,
                near: data.f32(camera + CAMERA_NEAR)?,
                far: data.f32(camera + CAMERA_FAR)?,
            },
            animations: animations
                .flat_map(|list| archive.pointer_array(list))
                .map(|animation| CameraAnimation::read(archive, animation))
                .collect::<Result<_, _>>()?,
        }))
    }

    /// The camera at a moment of one of its movements, or at rest when it does not have it.
    #[must_use]
    pub fn moment(&self, animation: usize, frame: f32) -> CameraMoment {
        self.animations
            .get(animation)
            .map_or(self.rest, |animation| animation.sample(frame, &self.rest))
    }
}
