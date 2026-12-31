use capsule_content::definition::PortraitPose;
use capsule_model::scene::{FlatArea, Framing, ScreenPart};
use capsule_render::scene::{CameraView, Lens, LensShape};
use glam::{IVec2, UVec2, Vec2, Vec3};

use super::PortraitError;

/// Most pixels of a picture along an axis.
const GREATEST_LENGTH: u32 = 4096;
/// Nearest and farthest distances drawn, 1 being the distance of the place the camera looks at.
const DEPTHS: [f32; 2] = [0.1, 4.0];

/// The picture a borg poses for, whose middle is the place the camera looks at, and the part of it that is kept.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PortraitFrame {
    /// Width and height of the picture.
    pub size: UVec2,
    /// Upper left pixel of what is kept.
    pub corner: UVec2,
    /// Width and height of what is kept.
    pub kept: UVec2,
    /// Where what is kept goes on the surface of the icon.
    pub area: FlatArea,
    /// The camera, the place it looks at being the origin.
    pub camera: CameraView,
}

impl PortraitFrame {
    /// What it takes to see `wanted` of the surface of an icon, with `density` pixels for each unit.
    pub fn new(pose: &PortraitPose, wanted: FlatArea, density: f32) -> Result<Self, PortraitError> {
        let place = Vec2::from(pose.place);
        let least = ((wanted.least - place) * density).floor().as_ivec2();
        let greatest = ((wanted.greatest - place) * density).ceil().as_ivec2();
        let half = least.abs().max(greatest.abs()).as_uvec2();
        let size = half.saturating_mul(UVec2::splat(2));
        if size.min_element() == 0 || size.max_element() > GREATEST_LENGTH {
            let (width, height) = size.into();
            return Err(PortraitError::Size { width, height });
        }
        let corner = IVec2::new(least.x, -greatest.y) + half.as_ivec2();
        let shown = half.as_vec2() / density / pose.size;
        let framing = Framing::new(ScreenPart::WHOLE, shown.x / shown.y);
        let field_of_view = (shown.y / framing.spread.y / pose.distance).atan() * 2.0;
        let [near, far] = DEPTHS.map(|depth| depth * pose.distance);
        Ok(Self {
            size,
            corner: corner.as_uvec2(),
            kept: (greatest - least).as_uvec2(),
            area: FlatArea {
                least: place + least.as_vec2() / density,
                greatest: place + greatest.as_vec2() / density,
            },
            camera: CameraView {
                eye: Vec3::Z * pose.distance,
                focus: Vec3::ZERO,
                roll: 0.0,
                lens: Lens {
                    shape: LensShape::Perspective {
                        field_of_view: field_of_view.to_degrees(),
                    },
                    near,
                    far,
                },
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(place: [f32; 2], size: f32) -> PortraitPose {
        PortraitPose {
            movement: "idle".to_owned(),
            tick: 0,
            turn: [0.0; 3],
            focus: [0.0; 3],
            distance: 500.0,
            size,
            place,
            ..PortraitPose::default()
        }
    }

    const ICON: FlatArea = FlatArea {
        least: Vec2::new(100.0, -20.0),
        greatest: Vec2::new(172.0, 76.0),
    };

    #[test]
    fn what_is_kept_covers_the_icon() {
        let frame = PortraitFrame::new(&pose([130.2, 40.0], 0.5), ICON, 3.0).expect("a frame");
        assert!(frame.area.least.cmple(ICON.least).all() && frame.area.greatest.cmpge(ICON.greatest).all());
        assert!((frame.area.size() * 3.0).abs_diff_eq(frame.kept.as_vec2(), 1e-3));
        assert!((frame.corner + frame.kept).cmple(frame.size).all(), "{frame:?}");
        // The place the camera looks at is in the middle of the picture, whose rows go downwards.
        let middle = frame.size.as_vec2() / 2.0 - frame.corner.as_vec2();
        let place =
            Vec2::new(frame.area.least.x, frame.area.greatest.y) + middle / 3.0 * Vec2::new(1.0, -1.0);
        assert!(place.abs_diff_eq(Vec2::new(130.2, 40.0), 1e-3), "{place}");
    }

    #[test]
    fn a_unit_of_the_model_has_the_size_of_the_pose() {
        let frame = PortraitFrame::new(&pose([130.0, 40.0], 0.5), ICON, 3.0).expect("a frame");
        let size = frame.size.as_vec2();
        let framing = Framing::alone(ScreenPart::WHOLE, size.x / size.y);
        let seen = frame.camera.lens.projection(framing) * frame.camera.view();
        let place = seen.project_point3(Vec3::new(20.0, 10.0, 0.0)).truncate() * size / 2.0;
        // Half a unit of the icon for a unit of the model, and three pixels for a unit of the icon.
        assert!(place.abs_diff_eq(Vec2::new(30.0, 15.0), 1e-2), "{place}");
    }

    #[test]
    fn a_picture_that_is_too_large_is_refused() {
        let far = PortraitFrame::new(&pose([1.0e5, 0.0], 0.5), ICON, 3.0);
        assert!(matches!(far, Err(PortraitError::Size { .. })));
    }
}
