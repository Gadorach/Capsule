use capsule_disc::bytes::OutOfBounds;
use glam::Vec3;

use crate::hsd::Archive;

const SCENE_FOG: usize = 0x0c;
const FOG_NEAR: usize = 0x08;
const FOG_FAR: usize = 0x0c;
const FOG_COLOUR: usize = 0x10;

/// A haze that thickens evenly with the distance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fog {
    /// Colour of what is too far to be seen.
    pub colour: Vec3,
    /// Distance at which the haze begins.
    pub near: f32,
    /// Distance from which only the haze is seen.
    pub far: f32,
}

impl Fog {
    /// Reads the fog of the scene stored at `scene`, if it has one.
    pub(crate) fn read(archive: &Archive, scene: usize) -> Result<Option<Self>, OutOfBounds> {
        let Some(fogs) = archive.pointer(scene + SCENE_FOG) else {
            return Ok(None);
        };
        let Some(fog) = archive.pointer(fogs) else {
            return Ok(None);
        };
        let data = archive.data();
        let [red, green, blue, _] = data.u32(fog + FOG_COLOUR)?.to_be_bytes();
        Ok(Some(Self {
            colour: Vec3::new(red.into(), green.into(), blue.into()) / f32::from(u8::MAX),
            near: data.f32(fog + FOG_NEAR)?,
            far: data.f32(fog + FOG_FAR)?,
        }))
    }
}
