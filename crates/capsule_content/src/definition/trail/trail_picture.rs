use capsule_model::scene::SceneFile;
use capsule_model::texture::TextureImage;
use serde::{Deserialize, Serialize};

use crate::asset::PictureReference;

/// A picture stretched along a trail.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrailPicture {
    /// The picture.
    pub picture: PictureReference,
    /// Its places on the two ends of the trail, in pixels, from the last place of the weapon on.
    pub rows: Vec<[[f32; 2]; 2]>,
}

impl TrailPicture {
    /// The ribbon to be stretched, `image` being the picture.
    #[must_use]
    pub fn ribbon(&self, image: &TextureImage) -> SceneFile {
        let rows: Vec<_> = self.rows.iter().map(|row| row.map(Into::into)).collect();
        SceneFile::ribbon(image, &rows)
    }
}
