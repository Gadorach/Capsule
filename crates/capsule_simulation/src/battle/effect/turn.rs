use capsule_content::definition::effect::SharedSpin;
use fastrand::Rng;
use glam::{Quat, Vec3};

const FULL_TURN: f32 = 360.0;

/// Angles in degrees around the axes, which chance chooses for some of them, X first.
pub(super) fn any_angles(axes: [bool; 3], chance: &mut Rng) -> Vec3 {
    axes.map(|is_any| if is_any { chance.f32() * FULL_TURN } else { 0.0 })
        .into()
}

/// What chance makes of a turn that two axes share, in degrees around each axis.
pub(super) fn shared_turn(spin: SharedSpin, chance: &mut Rng) -> Vec3 {
    let mut turns = [0.0; 3];
    let share = chance.f32();
    for (axis, share) in spin.axes.into_iter().zip([share, 1.0 - share]) {
        let turn = if chance.bool() { spin.turn } else { -spin.turn };
        if let Some(turns) = turns.get_mut(axis) {
            *turns += turn * share;
        }
    }
    turns.into()
}

/// A turn by some angles in degrees, around X first, then around Y, then around Z.
pub(super) fn turned(angles: Vec3) -> Quat {
    Quat::from_rotation_z(angles.z.to_radians())
        * Quat::from_rotation_y(angles.y.to_radians())
        * Quat::from_rotation_x(angles.x.to_radians())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_some_axes_turn_at_random() {
        let angles = any_angles([false, true, false], &mut Rng::with_seed(3));
        assert_eq!((angles.x, angles.z), (0.0, 0.0));
        assert!((0.0..FULL_TURN).contains(&angles.y) && angles.y != 0.0);
    }

    #[test]
    fn chance_shares_a_turn_between_two_axes() {
        let spin = SharedSpin {
            turn: 8.0,
            axes: [0, 2],
        };
        let turns = shared_turn(spin, &mut Rng::with_seed(5));
        assert!(
            (turns.x.abs() + turns.z.abs() - 8.0).abs() < 1e-4 && turns.y == 0.0,
            "{turns}"
        );
    }

    #[test]
    fn x_turns_before_the_others() {
        let place = turned(Vec3::new(90.0, 0.0, 90.0)) * Vec3::Y;
        assert!(place.abs_diff_eq(Vec3::Z, 1e-6), "{place}");
    }
}
