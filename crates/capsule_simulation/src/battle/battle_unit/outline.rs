use capsule_content::definition::borg::BodyDefinition;
use capsule_content::definition::borg::combat::{ProjectileDefinition, SwingSolid, Volume};
use glam::{Affine3A, Vec3};

use super::BattleUnit;
use crate::battle::projectile::ProjectileHost;
use crate::contact::ConvexVolume;
use crate::unit::{Aimable, Struck, UnitId};

/// The body of a unit, as the others meet it.
impl BattleUnit {
    /// Place the distances to the targets are measured from.
    pub(in crate::battle) fn aim_origin(&self) -> Vec3 {
        let joint = self.profile().borg.aim.joint;
        joint.map_or(self.state().position, |joint| {
            self.pose.joint(Some(joint)).translation.into()
        })
    }

    /// Place of its hips, which its whole body tilts around.
    pub(in crate::battle) fn hips(&self) -> Vec3 {
        let hips = self.profile().borg.aim.tilting_joint;
        hips.map_or_else(
            || self.state().position + Vec3::Y * self.body().hip_height,
            |joint| self.pose.joint(Some(joint)).translation.into(),
        )
    }

    /// The way its hips face, or nowhere for a borg without any.
    pub(in crate::battle) fn hips_way(&self) -> Vec3 {
        let hips = self.profile().borg.aim.tilting_joint;
        hips.map_or(Vec3::ZERO, |joint| {
            self.pose.joint(Some(joint)).matrix3.z_axis.into()
        })
    }

    /// The axes of the joint, or of the part of the body, that something leaves it from.
    pub(in crate::battle) fn muzzle(&self, shot: &ProjectileDefinition) -> Affine3A {
        self.pose.muzzle(&self.profile().borg, shot)
    }

    /// The measures of its body at the size it has now.
    pub(in crate::battle) fn body(&self) -> BodyDefinition {
        self.profile().borg.body.of_size(self.state().size)
    }

    /// Place the others aim at.
    #[must_use]
    pub fn target_point(&self) -> Vec3 {
        self.targeted_part().map_or_else(
            || self.state().position + Vec3::Y * self.body().centre_height,
            |part| self.centre_of(part),
        )
    }

    /// Square of the distance to the nearest of the parts of the body the others aim at.
    pub(in crate::battle) fn target_distance_squared(&self, origin: Vec3) -> f32 {
        let parts = self.profile().borg.target_volumes.iter();
        parts
            .map(|part| self.centre_of(part).distance_squared(origin))
            .reduce(f32::min)
            .unwrap_or_else(|| self.target_point().distance_squared(origin))
    }

    fn centre_of(&self, part: &Volume) -> Vec3 {
        let transform = self.pose.volume_axes(part.joint);
        transform.transform_point3(part.centre.into())
    }

    /// Whether the others can aim at it.
    pub(in crate::battle) fn can_be_aimed_at(&self) -> bool {
        let state = self.state();
        self.is_fighting() && !state.body.is_untouchable && !state.is_carried
    }

    /// What the others can aim at, `id` being the unit.
    pub(in crate::battle) fn aimable(&self, id: UnitId) -> Aimable {
        let size = self.state().size;
        let radius = self.targeted_part().map_or(0.0, |part| part.shape.radius());
        Aimable {
            what: Struck::Unit(id),
            unit: id,
            place: self.state().position,
            centre: self.target_point(),
            radius: radius * size,
            hip_height: self.profile().borg.body.hip_height * size,
            height: self.body().height,
        }
    }

    /// What the projectiles of a team that have struck it know about it, `unit` being its number.
    pub(in crate::battle) fn as_host(&self, unit: UnitId, team: usize) -> ProjectileHost {
        let state = self.state();
        ProjectileHost {
            unit,
            is_there: self.is_fighting() && !state.was_waited_for,
            is_ally: state.team == team,
            position: state.position,
            height: self.body().height,
            aim_point: state.aim_point,
        }
    }

    fn targeted_part(&self) -> Option<&Volume> {
        let borg = &self.profile().borg;
        borg.target_volumes.first().or_else(|| borg.hurt_volumes.first())
    }

    /// Whether a hit on a part of its body that follows a joint does nothing to it.
    pub(in crate::battle) fn is_harmless_on(&self, joint: Option<usize>) -> bool {
        let exposed = self.state().exposed_joints.as_ref();
        joint.is_some_and(|joint| exposed.is_some_and(|joints| !joints.contains(&joint)))
    }

    /// Everything that can be hit.
    pub(in crate::battle) fn hurt_volumes(&self) -> Vec<ConvexVolume> {
        let borg = &self.profile().borg;
        let size = self.state().size;
        let parts = borg.hurt_volumes.iter();
        parts
            .map(|volume| ConvexVolume::new(volume, &self.pose.volume_axes(volume.joint), size))
            .collect()
    }

    /// What is solid in what it does, besides its body.
    pub(super) fn solids(&self) -> impl Iterator<Item = &SwingSolid> {
        let swings = self.state().layers().filter_map(|layer| layer.swing.as_ref());
        swings.flat_map(|swing| swing.solids(self.profile().swing(&swing.name)))
    }

    /// Everything that keeps the other units away.
    #[must_use]
    pub fn push_volumes(&self) -> Vec<ConvexVolume> {
        let borg = &self.profile().borg;
        let size = self.state().size;
        let solids = self.solids().filter(|solid| solid.pushes);
        let volumes = borg.push_volumes.iter().chain(solids.map(|solid| &solid.volume));
        volumes
            .map(|volume| ConvexVolume::new(volume, &self.pose.volume_axes(volume.joint), size))
            .collect()
    }
}
