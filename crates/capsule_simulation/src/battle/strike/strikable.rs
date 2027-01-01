use capsule_content::definition::borg::combat::{ShotChange, SwingShell};
use glam::Affine3A;

use super::{GuardedSide, StruckPart};
use crate::arena::StandingDecor;
use crate::battle::{BattleUnit, Obstacle, Projectile};
use crate::contact::ConvexVolume;
use crate::unit::{Struck, UnitId};

/// Size of what keeps the one of its definition.
pub(super) const NEUTRAL_SCALE: f32 = 1.0;

/// A part of something that can be struck.
pub(super) struct StrikablePart {
    /// What it is on.
    pub(super) spot: StruckPart,
    pub(super) volume: ConvexVolume,
    /// The only side it guards, if it guards and does not do it on all of them.
    pub(super) side: Option<GuardedSide>,
}

/// Something that can be struck.
pub(super) struct Strikable {
    pub(super) struck: Struck,
    /// The unit it is, or that it belongs to, if it belongs to anyone.
    pub(super) owner: Option<UnitId>,
    pub(super) team: Option<usize>,
    /// What its size is multiplied by.
    pub(super) scale: f32,
    /// Whether it stops what comes at it before anything behind it is struck.
    pub(super) guards: bool,
    /// Whether it is a shield that its unit holds before itself.
    pub(super) is_shield: bool,
    /// Whether what strikes it cannot strike its unit any more.
    pub(super) covers_owner: bool,
    /// Whether what its unit does strikes it.
    pub(super) meets_owner: bool,
    /// Whether what its unit does never strikes it.
    pub(super) avoids_owner: bool,
    /// Whether its allies only strike it with what reaches the units that burst.
    pub(super) resists_allies: bool,
    /// What it changes in the shots that go through it, when nothing else can touch it.
    pub(super) alters: Vec<ShotChange>,
    /// Whether nothing is seen nor heard of what strikes it.
    pub(super) is_unmarked: bool,
    /// Whether only what strikes nothing but units reaches it.
    pub(super) is_safe: bool,
    /// What it is made of, the last ones being the first that a hit looks for.
    pub(super) parts: Vec<StrikablePart>,
}

impl Strikable {
    /// A unit, and what guards it.
    pub(super) fn of_unit(id: UnitId, unit: &BattleUnit) -> impl Iterator<Item = Self> {
        let state = unit.state();
        let shells = state.layers().filter_map(|layer| layer.swing.as_ref());
        let shells: Vec<&SwingShell> = shells
            .flat_map(|swing| swing.shells(unit.profile().swing(&swing.name)))
            .filter(|shell| !shell.is_untouchable)
            .collect();
        let part = |guards| Self {
            struck: Struck::Unit(id),
            owner: Some(id),
            team: Some(state.team),
            scale: state.size,
            guards,
            is_shield: false,
            covers_owner: false,
            meets_owner: false,
            avoids_owner: false,
            resists_allies: state.is_bursting,
            alters: Vec::new(),
            is_unmarked: false,
            is_safe: state.is_safe(),
            parts: Vec::new(),
        };
        let mut body = part(false);
        let hurt_volumes = unit.profile().borg.hurt_volumes.iter().map(|part| part.joint);
        body.parts.extend(
            hurt_volumes
                .zip(unit.hurt_volumes())
                .map(|(joint, volume)| StrikablePart {
                    spot: StruckPart::Joint(joint),
                    volume,
                    side: None,
                }),
        );
        body.parts.extend(volumes(unit, &shells, false));
        let guard = Self {
            parts: volumes(unit, &shells, true),
            ..part(true)
        };
        let shield = Self {
            is_shield: true,
            parts: shields(unit).collect(),
            ..part(true)
        };
        [body, guard, shield]
            .into_iter()
            .filter(|strikable| unit.is_fighting() && !strikable.parts.is_empty())
    }

    /// Something that stands on the stage, which belongs to nobody.
    pub(super) fn of_obstacle(index: usize, obstacle: &Obstacle) -> Self {
        Self::of_scenery(Struck::Obstacle(index), obstacle.volumes())
    }

    /// A decoration of the stage, which belongs to nobody.
    pub(super) fn of_decor(index: usize, decor: &StandingDecor) -> Self {
        Self::of_scenery(Struck::Decor(index), decor.volumes.iter().cloned())
    }

    /// Something of the stage with the volumes it fills.
    fn of_scenery(struck: Struck, volumes: impl IntoIterator<Item = ConvexVolume>) -> Self {
        Self {
            struck,
            owner: None,
            team: None,
            scale: NEUTRAL_SCALE,
            guards: false,
            is_shield: false,
            covers_owner: false,
            meets_owner: false,
            avoids_owner: false,
            resists_allies: false,
            alters: Vec::new(),
            is_unmarked: false,
            is_safe: false,
            parts: volumes
                .into_iter()
                .map(|volume| StrikablePart {
                    spot: StruckPart::Joint(None),
                    volume,
                    side: None,
                })
                .collect(),
        }
    }

    /// What a unit has shot, `owner` being this unit.
    pub(super) fn of_projectile<'a>(
        projectile: &'a Projectile,
        owner: &'a BattleUnit,
    ) -> impl Iterator<Item = Self> + 'a {
        let mut geometry = None;
        let shells = projectile
            .swing
            .shells(projectile.profile.swing(&projectile.swing.name));
        let shells = shells.filter(|shell| !shell.is_untouchable && projectile.can_be_struck());
        shells.map(move |shell| {
            // A projectile without a hittable shell needs no pose here.
            let (place, scale, covers_owner) = *geometry.get_or_insert_with(|| {
                (
                    projectile.placement(),
                    projectile.hit_scales().1,
                    projectile.definition().is_some_and(|d| d.covers_owner),
                )
            });
            let strike = projectile.profile.borg.strikes.get(&shell.hit.strike);
            Self {
                struck: Struck::Thing(projectile.number),
                owner: Some(projectile.owner),
                team: Some(projectile.team()),
                scale,
                guards: shell.guards,
                is_shield: false,
                covers_owner,
                meets_owner: strike.is_some_and(|strike| strike.reaches_owner),
                avoids_owner: projectile.spares_owner,
                resists_allies: false,
                alters: strike
                    .map(|strike| strike.alters_shots.clone())
                    .unwrap_or_default(),
                is_unmarked: strike.is_some_and(|strike| strike.spark.is_none()),
                // What guards a unit that nothing can strike cannot be struck either.
                is_safe: shell.guards && owner.state().is_safe(),
                parts: vec![StrikablePart {
                    spot: StruckPart::Joint(None),
                    volume: ConvexVolume::new(&shell.hit.volume, &place, scale),
                    side: side(shell, &place),
                }],
            }
        })
    }
}

/// Where the shields that a unit holds and that guard it are.
fn shields(unit: &BattleUnit) -> impl Iterator<Item = StrikablePart> {
    let state = unit.state();
    let borg = &unit.profile().borg;
    let held = borg.parts.iter().filter(|_| !state.is_guardless);
    let held = held.filter(|(name, _)| state.part_size(name) > 0.0);
    let held = held.filter_map(|(name, part)| {
        let shells = borg.shells.get(part.guard.as_ref()?)?;
        Some((name, shells, unit.pose().shield(name, part)?))
    });
    held.flat_map(move |(name, shells, place)| {
        let shells = shells.iter().filter(|shell| shell.guards);
        shells.map(move |shell| StrikablePart {
            spot: StruckPart::Shield(name.clone()),
            volume: ConvexVolume::new(&shell.hit.volume, &place, state.size),
            side: side(shell, &place),
        })
    })
}

/// Where the shells of a unit are, either the ones that guard it or the others.
fn volumes(unit: &BattleUnit, shells: &[&SwingShell], guards: bool) -> Vec<StrikablePart> {
    let scale = unit.state().size;
    let is_guardless = unit.state().is_guardless;
    let shells = shells
        .iter()
        .filter(|shell| (shell.guards && !is_guardless) == guards);
    shells
        .map(|shell| {
            let volume = &shell.hit.volume;
            let place = unit.pose().volume_axes(volume.joint);
            StrikablePart {
                spot: StruckPart::Joint(volume.joint),
                volume: ConvexVolume::new(volume, &place, scale),
                side: side(shell, &place),
            }
        })
        .collect()
}

/// The only side a shell guards, `place` being the transform of its joint.
fn side(shell: &SwingShell, place: &Affine3A) -> Option<GuardedSide> {
    if shell.guards {
        GuardedSide::of(&shell.hit.volume, place)
    } else {
        None
    }
}
