use capsule_content::definition::borg::combat::{ProjectileDefinition, UnaimedDirection};
use glam::{Affine3A, Quat, Vec3};

use crate::battle::BattleUnit;

/// Where a projectile leaves a unit from, and the ways it can go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Departure {
    /// Where it leaves from.
    pub(super) origin: Vec3,
    /// Way to what it is aimed at, when nothing prevents it.
    pub(super) aimed: Option<Vec3>,
    /// Way it goes otherwise.
    pub(super) unaimed: Vec3,
    /// Position it goes to, relative to its target.
    pub(super) target_offset: Vec3,
}

impl Departure {
    /// Looks where a unit shoots from, `goal` being what the projectile is aimed at.
    ///
    /// `place` replaces the joint of the unit.
    pub(super) fn new(
        definition: &ProjectileDefinition,
        unit: &BattleUnit,
        place: Option<Affine3A>,
        goal: Option<Vec3>,
    ) -> Self {
        let joint = place.unwrap_or_else(|| unit.muzzle(definition));
        let double = unit.state().double.filter(|_| definition.leaves_double);
        let away = double.map_or(Vec3::ZERO, |double| double.away);
        let origin = joint.transform_point3(definition.offset.into()) + away;
        let axes = definition
            .axis_joint
            .map_or(joint, |slot| unit.pose().joint(Some(slot)));
        let turn = if definition.turns_with_torso {
            unit.state().torso_turn
        } else {
            0.0
        };
        let axis = definition.axis.and_then(|axis| {
            let axis = Quat::from_rotation_y(turn.to_radians()) * Vec3::from(axis);
            axes.transform_vector3(axis).try_normalize()
        });
        let front = place.map_or_else(
            || unit.state().facing.vector(),
            |place| Vec3::from(place.matrix3.z_axis).normalize_or(Vec3::Z),
        );
        let axis = axis.unwrap_or(front);
        let target_offset = joint.transform_vector3(definition.target_offset.into());
        let limit = libm::cosf(definition.aim_angle.to_radians());
        let aimed = goal.and_then(|goal| (goal + target_offset - origin).try_normalize());
        Self {
            origin,
            aimed: aimed.filter(|way| way.dot(axis) >= limit),
            unaimed: match definition.unaimed {
                UnaimedDirection::Axis => axis,
                UnaimedDirection::LevelAxis => axis.with_y(0.0).try_normalize().unwrap_or(axis),
                UnaimedDirection::Front => front,
                UnaimedDirection::Joint(slot) => {
                    let axis = unit.pose().joint(Some(slot)).matrix3.z_axis;
                    Vec3::from(axis).try_normalize().unwrap_or(front)
                }
            },
            target_offset,
        }
    }
}
