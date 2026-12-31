use glam::{EulerRot, Mat3, Vec3};

use crate::battle::orientation::pointing_with_height;

/// How a projectile looks besides its size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ProjectileLook {
    /// Direction its height is as close to as it can be, of length 1.
    pub(super) height: Vec3,
    /// The way its front points, of length 1, or nothing for the way it goes.
    pub(super) facing: Option<Vec3>,
    /// Angles it has turned by around its own axes since it pointed along its direction, in degrees.
    pub(super) turn: Vec3,
    /// What its size is multiplied by along its own axes, that of its hits too.
    pub(super) proportions: Vec3,
    /// What the size of its piece is multiplied by along its own axes.
    pub(super) stretch: Vec3,
    /// From 0 when nothing of it is seen to 1.
    pub(super) opacity: f32,
    /// Colour added to its own.
    pub(super) glow: Vec3,
    /// Whether it only turns around the vertical line.
    pub(super) is_upright: bool,
    /// How far it is seen and strikes from the way it flies along.
    pub(super) shift: Vec3,
    /// Ticks its pieces have spun for, or nothing for those since it appeared.
    pub(super) spun: Option<f32>,
}

impl Default for ProjectileLook {
    fn default() -> Self {
        Self {
            height: Vec3::Y,
            facing: None,
            turn: Vec3::ZERO,
            proportions: Vec3::ONE,
            stretch: Vec3::ONE,
            opacity: 1.0,
            glow: Vec3::ZERO,
            is_upright: false,
            shift: Vec3::ZERO,
            spun: None,
        }
    }
}

impl ProjectileLook {
    /// The look on the way to another one, `share` going from 0 to 1.
    pub(super) fn towards(&self, next: &Self, share: f32) -> Self {
        Self {
            height: self.height.lerp(next.height, share).normalize_or(next.height),
            facing: next.facing.map(|facing| {
                let before = self.facing.unwrap_or(facing);
                before.lerp(facing, share).normalize_or(facing)
            }),
            turn: self.turn.lerp(next.turn, share),
            proportions: self.proportions.lerp(next.proportions, share),
            stretch: self.stretch.lerp(next.stretch, share),
            opacity: self.opacity + (next.opacity - self.opacity) * share,
            glow: self.glow.lerp(next.glow, share),
            is_upright: next.is_upright,
            shift: self.shift.lerp(next.shift, share),
            spun: next.spun.map(|spun| {
                let before = self.spun.unwrap_or(spun);
                before + (spun - before) * share
            }),
        }
    }

    /// The axes of something that goes along a direction of length 1.
    ///
    /// It turns around the axis it goes along, then across it, then around its height.
    pub(super) fn axes(&self, direction: Vec3) -> Mat3 {
        let turn = self.turn;
        let turned = Mat3::from_euler(
            EulerRot::YXZ,
            turn.y.to_radians(),
            turn.x.to_radians(),
            turn.z.to_radians(),
        );
        let direction = self.facing.unwrap_or(direction);
        let level = self.is_upright.then(|| direction.with_y(0.0));
        let direction = level.and_then(Vec3::try_normalize).unwrap_or(direction);
        pointing_with_height(direction, self.height) * turned
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_stays_upright_only_turns_around_the_vertical_line() {
        let look = ProjectileLook {
            is_upright: true,
            ..ProjectileLook::default()
        };
        let axes = look.axes(Vec3::new(0.6, 0.8, 0.0));
        assert!(axes.y_axis.abs_diff_eq(Vec3::Y, 0.001) && axes.z_axis.abs_diff_eq(Vec3::X, 0.001));
    }

    #[test]
    fn what_faces_a_way_does_not_point_along_its_direction() {
        let look = ProjectileLook {
            facing: Some(Vec3::X),
            ..ProjectileLook::default()
        };
        let front = look.axes(Vec3::Z) * Vec3::Z;
        assert!(front.abs_diff_eq(Vec3::X, 1e-5), "{front}");
    }

    #[test]
    fn a_look_changes_little_by_little() {
        let faint = ProjectileLook {
            turn: Vec3::new(0.0, 180.0, 0.0),
            opacity: 0.0,
            shift: Vec3::new(0.0, 4.0, 0.0),
            spun: Some(6.0),
            ..ProjectileLook::default()
        };
        let middle = ProjectileLook::default().towards(&faint, 0.5);
        assert_eq!(middle.opacity, 0.5);
        assert_eq!(middle.spun, Some(6.0));
        assert_eq!(middle.shift.y, 2.0);
        let front = middle.axes(Vec3::Z) * Vec3::Z;
        assert!(front.abs_diff_eq(Vec3::X, 0.001), "{front}");
    }
}
