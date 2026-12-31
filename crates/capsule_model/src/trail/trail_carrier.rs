use glam::{Affine3A, Mat3, Vec3};

use super::TrailShape;

/// Shortest movement that says which way something goes.
const LEAST_WAY: f32 = 0.001;

/// What a trail is tied to in a tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrailCarrier {
    /// Transform of what its ends are relative to.
    pub placement: Affine3A,
    /// Transform of the whole of what leaves it.
    pub base: Affine3A,
    /// How far this has gone in the tick.
    pub movement: Vec3,
}

impl TrailCarrier {
    /// The places of the two ends of a trail, relative to the base for one that goes with it.
    pub(super) fn ends(self, shape: &TrailShape) -> [Vec3; 2] {
        let placement = if shape.lies_across {
            self.across()
        } else {
            self.placement
        };
        let placement = if shape.follows_base {
            self.base.inverse() * placement
        } else {
            placement
        };
        shape.ends.map(|end| placement.transform_point3(end))
    }

    /// The transform of something that shows its side to the way it goes, whatever its turns.
    fn across(self) -> Affine3A {
        let way = if self.movement.length() > LEAST_WAY {
            self.movement.normalize()
        } else {
            Vec3::Z
        };
        let height = Vec3::from(self.placement.matrix3.y_axis);
        let (scale, _, place) = self.placement.to_scale_rotation_translation();
        height.cross(way).try_normalize().map_or(self.placement, |side| {
            let axes = Mat3::from_cols(side, way.cross(side), way);
            Affine3A::from_mat3_translation(axes * Mat3::from_diagonal(scale), place)
        })
    }
}
