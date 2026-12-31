use capsule_content::definition::shadow::ShadowShape;
use glam::{Affine3A, Mat3, Vec2, Vec3};

/// A shadow on the floor.
#[derive(Debug, Clone, PartialEq)]
pub struct PosedShadow {
    /// Its shape, by its name in the rules.
    pub shape: String,
    /// Joint it is under.
    pub joint: usize,
    /// Point it lies on.
    pub centre: Vec3,
    /// Direction the floor faces there.
    pub normal: Vec3,
    /// Way it points.
    pub ahead: Vec3,
    /// What it is multiplied by.
    pub size: f32,
    /// Share of the light it hides.
    pub opacity: f32,
}

impl PosedShadow {
    /// The shadow between this moment and the next one, `share` going from 0 to 1.
    pub fn towards(&self, next: &Self, share: f32) -> Self {
        Self {
            centre: self.centre.lerp(next.centre, share),
            ahead: self.ahead.lerp(next.ahead, share),
            opacity: self.opacity + (next.opacity - self.opacity) * share,
            ..next.clone()
        }
    }

    /// Its transform to the world, from a picture whose pixels are as large as units and whose centre is at the origin.
    pub fn placement(&self, shape: &ShadowShape) -> Affine3A {
        let across = self.normal.cross(self.ahead).try_normalize();
        let across = across.unwrap_or_else(|| self.normal.any_orthonormal_vector());
        let ahead = across.cross(self.normal);
        let (low, high) = (Vec2::from(shape.low), Vec2::from(shape.high));
        let pixels = Vec2::new(shape.part.size[0] as f32, shape.part.size[1] as f32);
        let stretch = (high - low) / pixels * self.size;
        let middle = (low + high) / 2.0 * self.size;
        Affine3A::from_mat3_translation(
            Mat3::from_cols(ahead * stretch.x, across * stretch.y, self.normal),
            self.centre + ahead * middle.x + across * middle.y,
        )
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::effect::PicturePart;

    use super::*;

    fn shadow() -> PosedShadow {
        PosedShadow {
            shape: "foot".to_owned(),
            joint: 16,
            centre: Vec3::new(5.0, 1.0, 0.0),
            normal: Vec3::Y,
            ahead: Vec3::new(3.0, 2.0, 0.0),
            size: 2.0,
            opacity: 0.5,
        }
    }

    #[test]
    fn a_shadow_lies_on_the_floor_and_points_ahead() {
        let shape = ShadowShape {
            part: PicturePart {
                corner: [0, 0],
                size: [64, 32],
            },
            low: [-24.0, -18.0],
            high: [72.0, 18.0],
            follows_light: true,
        };
        let placement = shadow().placement(&shape);
        let end = placement.transform_point3(Vec3::new(32.0, 0.0, 0.0));
        assert!(end.abs_diff_eq(Vec3::new(149.0, 1.0, 0.0), 1e-3), "{end}");
        let side = placement.transform_point3(Vec3::new(-32.0, 16.0, 0.0));
        assert!(side.abs_diff_eq(Vec3::new(-43.0, 1.0, -36.0), 1e-3), "{side}");
    }

    #[test]
    fn half_way_is_in_the_middle() {
        let next = PosedShadow {
            centre: Vec3::new(7.0, 1.0, 0.0),
            opacity: 0.0,
            ..shadow()
        };
        let middle = shadow().towards(&next, 0.5);
        assert_eq!((middle.centre.x, middle.opacity), (6.0, 0.25));
    }
}
