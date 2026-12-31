use bytemuck::{Pod, Zeroable};
use capsule_model::scene::Framing;
use glam::{Mat4, Vec3};

use crate::scene::{CameraView, LensShape};

/// Share of its distance to the camera a shape is pulled by, so that the surface it lies on does not hide it.
const PULL: f32 = 0.002;

/// What every shape reads.
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub(super) struct OverlayUniform {
    view_projection: Mat4,
    /// The place or the direction the shapes are pulled towards.
    pull: [f32; 4],
    /// Width and height of the picture in pixels, then the strength of the pull.
    size: [f32; 4],
}

impl OverlayUniform {
    /// The same view as the one of the scene, on a part of a picture of `size` pixels.
    pub(super) fn new(camera: &CameraView, framing: Framing, size: [f32; 2]) -> Self {
        let pull = match camera.lens.shape {
            LensShape::Perspective { .. } => camera.eye.extend(1.0),
            LensShape::Flat { size } => {
                let backwards = (camera.eye - camera.focus).try_normalize().unwrap_or(Vec3::Z);
                (backwards * size.max_element()).extend(0.0)
            }
        };
        Self {
            view_projection: camera.lens.projection(framing) * camera.view(),
            pull: pull.into(),
            size: [size[0], size[1], PULL, 0.0],
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;
    use crate::scene::Lens;

    fn pull(shape: LensShape) -> [f32; 4] {
        let camera = CameraView {
            eye: Vec3::new(0.0, 0.0, 50.0),
            focus: Vec3::ZERO,
            roll: 0.0,
            lens: Lens {
                shape,
                near: 1.0,
                far: 100.0,
            },
        };
        OverlayUniform::new(&camera, Framing::default(), [640.0, 480.0]).pull
    }

    #[test]
    fn shapes_come_towards_the_camera() {
        assert_eq!(
            pull(LensShape::Perspective { field_of_view: 40.0 }),
            [0.0, 0.0, 50.0, 1.0]
        );
        let size = Vec2::new(40.0, 30.0);
        assert_eq!(pull(LensShape::Flat { size }), [0.0, 0.0, 40.0, 0.0]);
    }
}
