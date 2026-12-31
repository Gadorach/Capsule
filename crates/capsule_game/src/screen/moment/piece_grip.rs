use capsule_model::scene::Fitting;
use capsule_render::scene::{CameraView, PictureView};
use glam::{Affine3A, Mat4, Vec3};

use crate::screen::LayerSpace;

/// Where a piece is for the mouse to take it on the picture of the player.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PieceGrip {
    /// Its layer, whose units are square.
    pub space: LayerSpace,
    /// Its place in its layer, without the units being square.
    pub root: Affine3A,
    /// Where it is, in square units.
    pub pivot: Vec3,
    /// From what is around it to the whole picture, whose sides are at -1 and 1.
    pub projection: Mat4,
    /// The way the camera of the layer looks.
    pub forward: Vec3,
}

impl PieceGrip {
    /// The grip of a piece whose first joint is at `root`, or nothing when it is behind the camera.
    pub fn new(
        root: Affine3A,
        fitting: Fitting,
        space: LayerSpace,
        camera: &CameraView,
        picture: &PictureView,
    ) -> Option<Self> {
        let place = Vec3::from(root.translation);
        let squared = Mat4::from_scale(space.squash().recip());
        Some(Self {
            space,
            root,
            pivot: space.place(place),
            projection: picture.around(place, fitting)? * squared,
            forward: (camera.focus - camera.eye).normalize_or(Vec3::NEG_Z),
        })
    }
}
