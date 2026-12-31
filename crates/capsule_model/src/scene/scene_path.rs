use glam::{Affine3A, Vec3};

use super::Spline;
use crate::DecodeError;
use crate::animation::Track;
use crate::hsd::Archive;
use crate::skeleton::Joint;

const ANIMATION_PATH: usize = 0x0c;
const JOINT_SPLINE: usize = 0x10;

/// A curve something follows during an animation.
#[derive(Debug, Clone, PartialEq)]
pub struct ScenePath {
    /// The curve.
    pub spline: Spline,
    /// Where the curve is.
    pub placement: Affine3A,
    /// Share of the length covered at each moment.
    pub progress: Track,
}

impl ScenePath {
    /// Reads the curve the animation stored at `animation` follows, if it has one.
    pub(super) fn read(
        archive: &Archive,
        animation: usize,
        progress: Track,
    ) -> Result<Option<Self>, DecodeError> {
        let Some(joint) = archive.pointer(animation + ANIMATION_PATH) else {
            return Ok(None);
        };
        let Some(spline) = archive.pointer(joint + JOINT_SPLINE) else {
            return Ok(None);
        };
        Ok(Some(Self {
            spline: Spline::read(archive, spline)?,
            placement: Joint::read_transform(archive.data(), joint)?,
            progress,
        }))
    }

    /// The place reached at a moment.
    #[must_use]
    pub fn place(&self, frame: f32) -> Option<Vec3> {
        let place = self.spline.place(self.progress.sample(frame)?)?;
        Some(self.placement.transform_point3(place))
    }
}
