use glam::Vec3;

use super::{CameraMoment, ScenePath};
use crate::DecodeError;
use crate::animation::{Track, VectorTrack, animation_length, decode_tracks};
use crate::hsd::Archive;

const CAMERA_OPTICS: usize = 0x00;
const CAMERA_EYE: usize = 0x04;
const CAMERA_FOCUS: usize = 0x08;

const PATH: u8 = 4;
const PLACE_X: u8 = 5;
const PLACE_Z: u8 = 7;
const ROLL: u8 = 9;
const FIELD_OF_VIEW: u8 = 10;
const NEAR: u8 = 11;
const FAR: u8 = 12;

/// How a place moves.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlaceTracks {
    /// Curve the place follows.
    pub path: Option<ScenePath>,
    /// Coordinates of the place.
    pub coordinates: VectorTrack,
}

impl PlaceTracks {
    /// The place at a moment, `rest` being used for what does not move.
    #[must_use]
    pub fn sample(&self, frame: f32, rest: Vec3) -> Vec3 {
        let rest = self
            .path
            .as_ref()
            .and_then(|path| path.place(frame))
            .unwrap_or(rest);
        self.coordinates.sample(frame, rest)
    }
}

/// One movement of a camera.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CameraAnimation {
    /// Moment of the last key, in frames.
    pub length: f32,
    /// Place of the camera.
    pub eye: PlaceTracks,
    /// Place the camera looks at.
    pub focus: PlaceTracks,
    /// Turn around the axis of the view, in radians.
    pub roll: Track,
    /// Vertical field of view, in degrees.
    pub field_of_view: Track,
    /// Nearest distance drawn.
    pub near: Track,
    /// Farthest distance drawn.
    pub far: Track,
}

impl CameraAnimation {
    /// Reads the movement described at `offset`.
    pub(super) fn read(archive: &Archive, offset: usize) -> Result<Self, DecodeError> {
        let mut camera = Self::default();
        if let Some(optics) = archive.pointer(offset + CAMERA_OPTICS) {
            camera.length = animation_length(archive, optics)?;
            for (channel, track) in decode_tracks(archive, optics)? {
                match channel {
                    ROLL => camera.roll = track,
                    FIELD_OF_VIEW => camera.field_of_view = track,
                    NEAR => camera.near = track,
                    FAR => camera.far = track,
                    _ => {}
                }
            }
        }
        for (field, place) in [(CAMERA_EYE, &mut camera.eye), (CAMERA_FOCUS, &mut camera.focus)] {
            let Some(animation) = archive
                .pointer(offset + field)
                .and_then(|place| archive.pointer(place))
            else {
                continue;
            };
            camera.length = camera.length.max(animation_length(archive, animation)?);
            for (channel, track) in decode_tracks(archive, animation)? {
                match channel {
                    PATH => place.path = ScenePath::read(archive, animation, track)?,
                    PLACE_X..=PLACE_Z => {
                        place.coordinates.axes[usize::from(channel - PLACE_X)] = track;
                    }
                    _ => {}
                }
            }
        }
        Ok(camera)
    }

    /// The camera at a moment, `rest` being used for what does not move.
    #[must_use]
    pub fn sample(&self, frame: f32, rest: &CameraMoment) -> CameraMoment {
        let number = |track: &Track, rest| track.sample(frame).unwrap_or(rest);
        CameraMoment {
            eye: self.eye.sample(frame, rest.eye),
            focus: self.focus.sample(frame, rest.focus),
            roll: number(&self.roll, rest.roll),
            field_of_view: number(&self.field_of_view, rest.field_of_view),
            near: number(&self.near, rest.near),
            far: number(&self.far, rest.far),
        }
    }
}
