use glam::{Affine3A, Quat, Vec3};

use super::{HeldPart, Joint};

/// A part of the model, such as a hand or a weapon, held by a joint of the body.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Attachment {
    /// Part of the model.
    pub part: usize,
    /// Slot of the joint of the body that holds it.
    pub slot: usize,
    /// Angles around X, Y and Z that joint is turned by under it, in radians.
    pub joint_rotation: Vec3,
    /// Position relative to that joint.
    pub translation: Vec3,
    /// Angles around X, Y and Z in radians.
    pub rotation: Vec3,
    /// What its size along each of its axes is multiplied by.
    pub size: Vec3,
    /// Whether it turns with the whole model rather than with that joint, which only carries it.
    pub is_upright: bool,
    /// How the whole of it then turns around that joint, along the axes of the model.
    pub swung: Quat,
    /// Whether it is told apart from the body, for something that only changes this part.
    pub is_apart: bool,
    /// Placement relative to the model instead, whatever the joint does.
    pub placed: Option<Affine3A>,
    /// How many times the body already holds the same part before this one.
    pub copy: usize,
}

impl Attachment {
    /// The part it holds.
    #[must_use]
    pub fn held(&self) -> HeldPart {
        HeldPart {
            part: self.part,
            copy: self.copy,
        }
    }

    /// A part held by a joint, its angles around X, Y and Z being in degrees.
    #[must_use]
    pub fn in_degrees(part: usize, slot: usize, translation: Vec3, angles: Vec3) -> Self {
        Self {
            part,
            slot,
            joint_rotation: Vec3::ZERO,
            translation,
            rotation: angles.map(f32::to_radians),
            size: Vec3::ONE,
            is_upright: false,
            swung: Quat::IDENTITY,
            is_apart: false,
            placed: None,
            copy: 0,
        }
    }

    /// Tells the parts that are held several times apart, in their order, the body itself never having those that are
    /// apart from it.
    pub fn number(held: &mut [Self]) {
        for position in 0..held.len() {
            let Some(&attachment) = held.get(position) else {
                return;
            };
            let same = |other: &&Self| other.part == attachment.part;
            let before = held.iter().take(position).filter(same);
            let before = before
                .filter(|other| other.is_apart == attachment.is_apart)
                .count();
            let of_body = held.iter().filter(same).filter(|other| !other.is_apart).count();
            let first = if attachment.is_apart { of_body.max(1) } else { 0 };
            if let Some(attachment) = held.get_mut(position) {
                attachment.copy = first + before;
            }
        }
    }

    /// Placement of the part relative to the model, given that of the joint that holds it.
    #[must_use]
    pub fn placement(&self, holder: &Affine3A) -> Affine3A {
        if let Some(placed) = self.placed {
            return placed;
        }
        let centre = Affine3A::from_translation(holder.translation.into());
        centre * Affine3A::from_quat(self.swung) * centre.inverse() * self.still_placement(holder)
    }

    fn still_placement(&self, holder: &Affine3A) -> Affine3A {
        let holder = *holder * Affine3A::from_quat(Joint::rotation(self.joint_rotation));
        if self.is_upright {
            Joint::transform(
                holder.transform_point3(self.translation),
                self.rotation,
                self.size,
            )
        } else {
            holder * Joint::transform(self.translation, self.rotation, self.size)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_part_in_two_hands_is_held_twice() {
        let held = |part, slot| Attachment::in_degrees(part, slot, Vec3::ZERO, Vec3::ZERO);
        let mut held = [held(1, 7), held(2, 5), held(1, 11)];
        Attachment::number(&mut held);
        assert_eq!(held.map(|attachment| attachment.copy), [0, 0, 1]);
    }

    #[test]
    fn a_part_that_is_apart_is_never_the_one_of_the_body() {
        let held = |is_apart| Attachment {
            is_apart,
            ..Attachment::in_degrees(1, 7, Vec3::ZERO, Vec3::ZERO)
        };
        let copies = |mut held: [Attachment; 3]| {
            Attachment::number(&mut held);
            held.map(|attachment| attachment.copy)
        };
        assert_eq!(copies([held(true); 3]), [1, 2, 3]);
        assert_eq!(copies([held(true), held(false), held(true)]), [1, 0, 2]);
        assert_eq!(copies([held(true), held(false), held(false)]), [2, 0, 1]);
    }

    #[test]
    fn a_swung_part_turns_around_its_joint_along_the_axes_of_the_model() {
        let holder = Joint::transform(Vec3::X, Vec3::Z * std::f32::consts::FRAC_PI_2, Vec3::ONE);
        let held = Attachment {
            swung: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
            ..Attachment::in_degrees(1, 7, Vec3::NEG_Y, Vec3::ZERO)
        };
        let place = held.placement(&holder).translation;
        assert!(
            place.abs_diff_eq(Vec3::new(1.0, 0.0, -1.0).into(), 1e-5),
            "{place}"
        );
    }

    #[test]
    fn a_turned_joint_moves_what_it_holds() {
        let held = Attachment {
            joint_rotation: Vec3::Z * std::f32::consts::FRAC_PI_2,
            ..Attachment::in_degrees(1, 7, Vec3::X, Vec3::ZERO)
        };
        let expected = Joint::transform(Vec3::Y, held.joint_rotation, Vec3::ONE);
        assert!(held.placement(&Affine3A::IDENTITY).abs_diff_eq(expected, 1e-5));
    }

    #[test]
    fn a_part_that_is_placed_ignores_its_joint() {
        let placed = Affine3A::from_translation(Vec3::Z);
        let held = Attachment {
            placed: Some(placed),
            ..Attachment::in_degrees(1, 7, Vec3::X, Vec3::ZERO)
        };
        let holder = Affine3A::from_translation(Vec3::Y);
        assert_eq!(held.placement(&holder), placed);
    }

    #[test]
    fn an_upright_part_does_not_turn_with_its_joint() {
        let holder = Joint::transform(Vec3::Y, Vec3::Z * std::f32::consts::FRAC_PI_2, Vec3::ONE);
        let turning = Attachment::in_degrees(1, 7, Vec3::X, Vec3::ZERO);
        let upright = Attachment {
            is_upright: true,
            ..turning
        };
        let above = Affine3A::from_translation(Vec3::Y * 2.0);
        assert!(upright.placement(&holder).abs_diff_eq(above, 1e-5));
        assert!(
            turning
                .placement(&holder)
                .translation
                .abs_diff_eq(above.translation, 1e-5)
        );
        assert!(!turning.placement(&holder).abs_diff_eq(above, 1e-5));
    }
}
