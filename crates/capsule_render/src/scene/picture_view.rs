use capsule_model::scene::{Fitting, Framing, ScreenPart};
use glam::{Mat4, Quat, Vec2, Vec3};

use super::CameraView;

/// Tells where the places of a scene are on the picture that shows it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PictureView {
    /// From the world to the part of the picture, whose sides are at -1 and 1.
    projection: Mat4,
    part: ScreenPart,
    spread: Vec2,
}

impl PictureView {
    /// A scene seen on a part of a picture of some shape, as a picture of its own when it is alone.
    #[must_use]
    pub fn new(camera: &CameraView, part: ScreenPart, is_alone: bool, aspect_ratio: f32) -> Self {
        let framing = Framing::of(part, is_alone, aspect_ratio);
        Self {
            projection: camera.lens.projection(framing) * camera.view(),
            part,
            spread: framing.spread,
        }
    }

    /// Where a place of something is, in shares of the width and of the height of the picture from its upper left
    /// corner, or nothing when it is behind the camera.
    #[must_use]
    pub fn place(&self, place: Vec3, fitting: Fitting) -> Option<Vec2> {
        let seen = self.projection * place.extend(1.0);
        if seen.w <= 0.0 {
            return None;
        }
        let place = fitting
            .change(self.spread)
            .apply(seen.truncate().truncate() / seen.w);
        let share = (place * Vec2::new(1.0, -1.0) + Vec2::ONE) / 2.0;
        Some(self.part.corner + share * self.part.size)
    }

    /// What goes from the world to the whole picture, whose sides are at -1 and 1, for what is around a place of
    /// something, or nothing when that place is behind the camera.
    #[must_use]
    pub fn around(&self, place: Vec3, fitting: Fitting) -> Option<Mat4> {
        let seen = self.projection * place.extend(1.0);
        if seen.w <= 0.0 {
            return None;
        }
        let place = seen.truncate().truncate() / seen.w;
        let change = fitting.change(self.spread);
        let fitted = stretched(change.scale, change.apply(place) - place * change.scale);
        let middle = self.part.corner * 2.0 + self.part.size - Vec2::ONE;
        let part = stretched(self.part.size, middle * Vec2::new(1.0, -1.0));
        Some(part * fitted * self.projection)
    }
}

/// Multiplies what is across and up a picture, then moves it.
fn stretched(scale: Vec2, shift: Vec2) -> Mat4 {
    Mat4::from_scale_rotation_translation(scale.extend(1.0), Quat::IDENTITY, shift.extend(0.0))
}

#[cfg(test)]
mod tests {
    use capsule_model::scene::Filling;

    use super::*;
    use crate::scene::{Lens, LensShape};

    const CAMERA: CameraView = CameraView {
        eye: Vec3::new(0.0, 0.0, 100.0),
        focus: Vec3::ZERO,
        roll: 0.0,
        lens: Lens {
            shape: LensShape::Perspective { field_of_view: 90.0 },
            near: 1.0,
            far: 1000.0,
        },
    };

    fn place(part: ScreenPart, aspect_ratio: f32, place: Vec3) -> Option<[f32; 2]> {
        let view = PictureView::new(&CAMERA, part, false, aspect_ratio);
        let place = view.place(place, Fitting::default())?;
        Some((place * 1000.0).round().div_euclid(Vec2::ONE).into())
    }

    #[test]
    fn a_place_is_where_the_picture_shows_it() {
        let whole = ScreenPart::WHOLE;
        let ratio = Framing::ORIGINAL_ASPECT_RATIO;
        assert_eq!(place(whole, ratio, Vec3::ZERO), Some([500.0, 500.0]));
        assert_eq!(
            place(whole, ratio, Vec3::new(0.0, 50.0, 0.0)),
            Some([500.0, 250.0])
        );
        assert_eq!(place(whole, ratio, Vec3::Z * 200.0), None);
        // A wider picture has more on both sides.
        let side = Vec3::new(100.0 * ratio, 0.0, 0.0);
        assert_eq!(place(whole, ratio * 2.0, side), Some([750.0, 500.0]));
        let right = ScreenPart::from([0.5, 0.0, 0.5, 1.0]);
        assert_eq!(place(right, ratio, Vec3::ZERO), Some([750.0, 500.0]));
    }

    #[test]
    fn what_is_around_a_place_goes_with_it() {
        let part = ScreenPart::from([0.5, 0.25, 0.5, 0.75]);
        let view = PictureView::new(&CAMERA, part, false, Framing::ORIGINAL_ASPECT_RATIO * 1.5);
        let held = Vec3::new(20.0, -10.0, 5.0);
        for filling in [Filling::Whole, Filling::Stretched, Filling::Reaching] {
            let fitting = Fitting {
                filling,
                hold: Vec2::new(1.0, 0.0),
                ..Fitting::default()
            };
            let seen = view.around(held, fitting).expect("a place before the camera");
            let seen = seen.project_point3(held).truncate();
            let share = (seen * Vec2::new(1.0, -1.0) + Vec2::ONE) / 2.0;
            let known = view.place(held, fitting).expect("a place before the camera");
            assert!(share.abs_diff_eq(known, 1e-4), "{share} {known}");
        }
        assert_eq!(view.around(Vec3::Z * 200.0, Fitting::default()), None);
    }
}
