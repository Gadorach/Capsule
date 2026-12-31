use capsule_model::scene::Framing;
use glam::camera::rh::proj::directx;
use glam::{Mat4, Vec2};

/// The optics of a camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lens {
    /// How the distance changes the size of what is seen.
    pub shape: LensShape,
    /// Nearest distance drawn.
    pub near: f32,
    /// Farthest distance drawn.
    pub far: f32,
}

/// How the distance changes the size of what is seen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LensShape {
    /// What is far is small.
    Perspective {
        /// Vertical field of view of what the original shows, in degrees.
        field_of_view: f32,
    },
    /// Everything keeps its size.
    ///
    /// The view starts at the camera, goes to its right and downwards, and stays in the middle of what is seen.
    Flat {
        /// Width and height of what the original shows.
        size: Vec2,
    },
}

impl Lens {
    /// From the camera to the screen, depth going from 1 near the camera to 0 far away.
    ///
    /// This order spreads the precision of floating-point depths evenly over the distance.
    #[must_use]
    pub fn projection(&self, framing: Framing) -> Mat4 {
        match self.shape {
            LensShape::Perspective { field_of_view } => {
                let half_height = (field_of_view.to_radians() / 2.0).tan() * framing.spread.y;
                let field_of_view = half_height.atan() * 2.0;
                directx::perspective(field_of_view, framing.aspect_ratio, self.far, self.near)
            }
            LensShape::Flat { size } => {
                let seen = size / 2.0 * framing.spread;
                let middle = size / 2.0 * Vec2::new(1.0, -1.0);
                let ([left, bottom], [right, top]) = ((middle - seen).into(), (middle + seen).into());
                directx::orthographic(left, right, bottom, top, self.far, self.near)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use capsule_model::scene::ScreenPart;
    use glam::Vec3;

    use super::*;

    /// Where a lens shows a place on a picture of some shape.
    fn seen(shape: LensShape, aspect_ratio: f32, place: Vec3) -> Vec3 {
        let lens = Lens {
            shape,
            near: 10.0,
            far: 1000.0,
        };
        let framing = Framing::new(ScreenPart::WHOLE, aspect_ratio);
        lens.projection(framing).project_point3(place)
    }

    #[test]
    fn a_flat_view_stays_in_the_middle_of_any_picture() {
        let size = Vec2::new(640.0, 448.0);
        let corner = |aspect_ratio| {
            let shape = LensShape::Flat { size };
            seen(shape, aspect_ratio, Vec3::new(0.0, 0.0, -10.0)).truncate()
        };
        assert!(corner(4.0 / 3.0).abs_diff_eq(Vec2::new(-1.0, 1.0), 1e-4));
        assert!(corner(8.0 / 3.0).abs_diff_eq(Vec2::new(-0.5, 1.0), 1e-4));
        assert!(corner(2.0 / 3.0).abs_diff_eq(Vec2::new(-1.0, 0.5), 1e-4));
    }

    #[test]
    fn a_camera_always_shows_what_the_original_does() {
        let corner = |aspect_ratio| {
            let shape = LensShape::Perspective { field_of_view: 90.0 };
            seen(shape, aspect_ratio, Vec3::new(4.0, 3.0, -3.0) * 10.0).truncate()
        };
        assert!(corner(4.0 / 3.0).abs_diff_eq(Vec2::ONE, 1e-4));
        assert!(corner(8.0 / 3.0).abs_diff_eq(Vec2::new(0.5, 1.0), 1e-4));
        assert!(corner(2.0 / 3.0).abs_diff_eq(Vec2::new(1.0, 0.5), 1e-4));
    }
}
