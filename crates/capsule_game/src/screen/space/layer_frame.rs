use capsule_model::scene::{CameraMoment, Framing, ScreenPart};
use capsule_screen::board::FLAT_SIZE;
use glam::{Vec2, Vec3};

/// Nearest place a camera looks at that tells where what it shows is, and not only which way it looks.
const NEAREST_FOCUS: f32 = 10.0;

/// The rectangle that the picture of a layer shows, some distance in front of its camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerFrame {
    /// Its distance to the camera.
    pub distance: f32,
    /// Its width and its height, on a picture of the original shape.
    pub size: Vec2,
}

impl LayerFrame {
    /// The one of a flat layer drawn on the whole screen, whose width is the one the player sees.
    pub const FLAT: Self = Self {
        distance: 0.0,
        size: Vec2::new(FLAT_SIZE.y * Framing::ORIGINAL_ASPECT_RATIO, FLAT_SIZE.y),
    };

    /// The one of a layer drawn on a part of the screen, where its camera looks at something if it has any.
    ///
    /// A camera that only looks some way shows as much there as a flat layer.
    pub fn of(camera: Option<&CameraMoment>, part: ScreenPart) -> Self {
        let Some(camera) = camera else {
            return Self {
                size: Self::FLAT.size * part.size,
                ..Self::FLAT
            };
        };
        let slope = (camera.field_of_view.to_radians() / 2.0).tan();
        let focus = camera.eye.distance(camera.focus);
        let distance = if focus > NEAREST_FOCUS {
            focus
        } else {
            FLAT_SIZE.y / 2.0 / slope
        };
        let height = distance * slope * 2.0;
        let width = height * part.aspect_ratio(Framing::ORIGINAL_ASPECT_RATIO);
        Self {
            distance,
            size: Vec2::new(width, height),
        }
    }

    /// The rectangle that the same picture shows at another distance, which is the same one for a flat layer.
    #[must_use]
    pub fn at(self, distance: f32) -> Self {
        if self.distance <= 0.0 || distance <= 0.0 {
            return self;
        }
        Self {
            distance,
            size: self.size * distance / self.distance,
        }
    }

    /// Its corners, in the axes of the camera, on a picture that shows `spread` times what the original does.
    pub fn corners(&self, spread: Vec2) -> [Vec3; 4] {
        let [across, up] = (self.size * spread / 2.0).to_array();
        [[-across, up], [across, up], [across, -up], [-across, -up]]
            .map(|[x, y]| Vec3::new(x, y, -self.distance))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn looking_at(focus: Vec3) -> CameraMoment {
        CameraMoment {
            eye: Vec3::ZERO,
            focus,
            roll: 0.0,
            field_of_view: 90.0,
            near: 10.0,
            far: 1000.0,
        }
    }

    #[test]
    fn a_frame_is_where_the_camera_looks() {
        let frame = LayerFrame::of(Some(&looking_at(Vec3::NEG_Z * 100.0)), ScreenPart::WHOLE);
        assert_eq!(frame.distance, 100.0);
        assert!((frame.size.y - 200.0).abs() < 1e-3);
        let direction = LayerFrame::of(Some(&looking_at(Vec3::NEG_Z)), ScreenPart::WHOLE);
        assert!((direction.size.y - FLAT_SIZE.y).abs() < 1e-3);
        assert!((direction.size.x - LayerFrame::FLAT.size.x).abs() < 1e-3);
    }

    #[test]
    fn a_frame_grows_with_its_distance() {
        let frame = LayerFrame::of(Some(&looking_at(Vec3::NEG_Z * 100.0)), ScreenPart::WHOLE);
        assert!((frame.at(50.0).size.y - 100.0).abs() < 1e-3);
        assert_eq!(LayerFrame::FLAT.at(50.0), LayerFrame::FLAT);
    }

    #[test]
    fn a_wider_picture_has_a_wider_frame() {
        let [corner, ..] = LayerFrame::FLAT.corners(Vec2::new(2.0, 1.0));
        assert_eq!(corner.x, -LayerFrame::FLAT.size.x);
        assert_eq!(corner.y, FLAT_SIZE.y / 2.0);
    }
}
