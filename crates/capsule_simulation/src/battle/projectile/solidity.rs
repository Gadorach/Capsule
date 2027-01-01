use capsule_content::definition::borg::combat::SwingSolid;
use glam::{Affine3A, Vec3};
use rhai::Dynamic;

use super::Projectile;
use crate::arena::{Foot, StageSphere, StandingPlatform};
use crate::contact::ConvexVolume;
use crate::unit::{Carrier, CarrierId};

/// What is solid in something that has been shot.
impl Projectile {
    /// The volumes that push what is solid too.
    pub(in crate::battle) fn push_volumes(&self) -> Vec<ConvexVolume> {
        self.volumes(|solid| solid.pushes)
    }

    /// The volumes the shadows of what is over it lie on.
    pub(in crate::battle) fn shaded_volumes(&self) -> Vec<ConvexVolume> {
        self.volumes(|solid| solid.pushes || solid.carries)
    }

    /// The volumes that stand in the way like the obstacles of the stage, if it is one.
    pub(super) fn obstacle_volumes(&self) -> Vec<ConvexVolume> {
        if self.definition().is_some_and(|definition| definition.is_obstacle) {
            self.push_volumes()
        } else {
            Vec::new()
        }
    }

    /// Where a straight line first goes into what stands in the way, as its behaviour sees it.
    pub(crate) fn obstacle_between(&self, from: Vec3, to: Vec3) -> Dynamic {
        self.dealings.obstacle_between(from, to)
    }

    /// The volumes that what stands on the stage keeps out.
    pub(in crate::battle) fn wall_volumes(&self) -> Vec<ConvexVolume> {
        self.volumes(|solid| solid.is_kept_out)
    }

    /// The spheres that the walls and the ceilings keep out.
    pub(in crate::battle) fn stage_spheres(&self) -> Vec<StageSphere> {
        let volumes = self.wall_volumes().into_iter();
        let spheres = volumes.filter_map(|volume| volume.sphere());
        spheres
            .map(|(centre, radius)| StageSphere {
                last: centre + self.previous - self.position,
                centre,
                radius,
            })
            .collect()
    }

    /// Number among what pushes of one of the parts that carry, if this part pushes too.
    pub(in crate::battle) fn pushing_platform(&self, platform: usize) -> Option<usize> {
        let mut platforms = self.solids().enumerate().filter(|(_, solid)| solid.carries);
        let (number, solid) = platforms.nth(platform)?;
        let before = self.solids().take(number).filter(|solid| solid.pushes);
        solid.pushes.then(|| before.count())
    }

    /// The parts the units can stand on, if it has any.
    pub(in crate::battle) fn carrier(&self) -> Option<Carrier> {
        let mut solids = self.solids().filter(|solid| solid.carries).peekable();
        solids.peek()?;
        let (before, now) = self.passage();
        let (scale_before, scale) = self.hit_scales();
        let platforms = solids.map(|solid| {
            [(before, scale_before), (now, scale)]
                .map(|(place, scale)| StandingPlatform::new(&solid.volume, &place, scale))
        });
        Carrier::new(CarrierId::Shot(self.number), platforms)
    }

    /// The foot by which it stands on what can carry it, if it has one.
    pub(in crate::battle) fn foot(&self) -> Option<Foot> {
        let foot = self.solids().find(|solid| solid.stands)?;
        let (before, now) = self.passage();
        let (scale_before, scale) = self.hit_scales();
        let (centre, radius) = ConvexVolume::new(&foot.volume, &now, scale).sphere()?;
        let (before, _) = ConvexVolume::new(&foot.volume, &before, scale_before).sphere()?;
        Some(Foot {
            centre,
            before,
            radius,
        })
    }

    /// How it has moved in this tick: the transform of all of it.
    pub(in crate::battle) fn last_shift(&self) -> Affine3A {
        let (before, now) = self.passage();
        now * before.inverse()
    }

    /// Moves it as something pushes it.
    pub(in crate::battle) fn push(&mut self, movement: Vec3) {
        self.position += movement;
    }

    fn volumes(&self, is_wanted: impl Fn(&SwingSolid) -> bool) -> Vec<ConvexVolume> {
        let mut solids = self.solids().filter(|solid| is_wanted(solid)).peekable();
        if solids.peek().is_none() {
            return Vec::new();
        }
        let place = self.placement();
        let (_, scale) = self.hit_scales();
        solids
            .map(|solid| ConvexVolume::new(&solid.volume, &place, scale))
            .collect()
    }

    /// Only these solids participate in the separate-shot pass. Hit
    /// volumes, shields, trails and riders have independent passes.
    pub(in crate::battle) fn needs_separation(&self) -> bool {
        self.solids().any(|s| s.stands || s.pushes || s.is_kept_out)
    }

    /// What is solid for now.
    fn solids(&self) -> impl Iterator<Item = &SwingSolid> {
        let parts = self.profile.swing(&self.swing.name);
        self.swing.solids(parts).filter(|_| !self.is_gone())
    }
}
