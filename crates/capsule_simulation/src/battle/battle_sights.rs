//! What a battle shows of what happens in it.

use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::effect::EffectDefinition;
use glam::{Affine3A, Mat3, Vec3};

use super::effect::{Anchored, EffectAnchor, EffectOrder, EffectPace, ShownEffect, StruckAnchor, UnitScene};
use super::orientation::{pointing_along, pointing_with_height};
use super::projectile::ProjectileSight;
use super::strike::{FoundHit, StrikeSource, StruckPart};
use super::{Battle, BattleError, BattleEvent, BattleUnit, Projectile};
use crate::unit::{Struck, UnitId};

impl Battle {
    /// What is only seen of the battle, for a moment.
    #[must_use]
    pub fn effects(&self) -> &[ShownEffect] {
        self.effects.shown()
    }

    /// Lets the effects go on for one tick.
    ///
    /// What a unit makes stands still with it, but for what goes on while the whole battle stands still.
    pub(super) fn advance_effects(&mut self) {
        let (units, stands_still) = (&self.units, self.stands_still());
        self.effects.advance(|effect| {
            let definition = effect.definition();
            let unit = units.get(effect.maker.0)?;
            let moves = !unit.is_still || stands_still && definition.goes_on;
            let ticks = if definition.keeps_unit_time {
                unit.state().tempo
            } else {
                1.0
            };
            moves.then(|| EffectPace {
                whirl_turn: unit.state().whirl_turn,
                ..EffectPace::of(ticks)
            })
        });
        let arena = &self.arena;
        self.effects
            .land(|place, top| arena.floor_at(place.x, place.z, top).height);
    }

    /// Tells how the lights change with what has just appeared.
    pub(super) fn report_light_fades(&mut self) {
        let fades = self.effects.take_light_fades().into_iter();
        self.events
            .extend(fades.map(|fade| BattleEvent::LightsFaded { fade }));
    }

    /// Moves the effects that stay on something, now that everything has moved.
    pub(super) fn follow_effects(&mut self) {
        let (units, projectiles, arena) = (&self.units, &self.projectiles, &*self.arena);
        self.effects.follow(|effect| match effect.anchor()? {
            EffectAnchor::Struck(anchor) => {
                struck_placement(units, projectiles, anchor).map(Anchored::Struck)
            }
            EffectAnchor::Maker => {
                let unit = units.get(effect.maker.0).filter(|unit| !unit.state().is_gone)?;
                let scene = UnitScene {
                    id: effect.maker,
                    unit,
                    arena,
                };
                scene.order((&effect.id, effect.definition())).map(Anchored::Made)
            }
        });
    }

    /// Shows what the units have asked for in this tick.
    pub(super) fn show_units(&mut self) -> Result<(), BattleError> {
        for index in 0..self.units.len() {
            let (asked, has_trodden) = self.units[index].take_effects();
            let known = &self.rules.effects;
            let tread = self.rules.definition.effects.tread.as_ref();
            let tread = tread.filter(|_| has_trodden).map(|tread| tread.as_str().into());
            let asked = asked
                .into_iter()
                .chain(tread)
                .map(|name| {
                    let (_, definition) = known_effect(known, &name)?;
                    Ok((name, definition.as_ref()))
                })
                .collect::<Result<Vec<_>, BattleError>>()?;
            let scene = UnitScene {
                id: UnitId(index),
                unit: &self.units[index],
                arena: &self.arena,
            };
            let lasting = asked.iter().filter(|(_, definition)| definition.lasts());
            let lasting: Vec<_> = lasting.map(|(name, _)| name.clone()).collect();
            if !scene.unit.keeps_showing() {
                self.effects.end_abandoned(scene.id, &lasting);
            }
            for name in self.unit_effects.choose(&scene, asked) {
                let effect = known_effect(known, &name)?;
                if lasting.contains(&name) && self.effects.shows(scene.id, &name) {
                    continue;
                }
                if let Some(order) = scene.order((effect.0, effect.1.as_ref())) {
                    self.effects.show(effect, order);
                }
            }
        }
        Ok(())
    }

    /// Shows a unit that explodes.
    pub(super) fn show_explosion(&mut self, unit: UnitId) -> Result<(), BattleError> {
        let borg = &self.units[unit.0].profile().borg;
        let usual = self.rules.definition.effects.explosion.as_ref();
        if let Some(explosion) = borg.explosion_effect.as_ref().or(usual) {
            let effect = known_effect(&self.rules.effects, explosion.as_str())?;
            let scene = UnitScene {
                id: unit,
                unit: &self.units[unit.0],
                arena: &self.arena,
            };
            if let Some(order) = scene.order((effect.0, effect.1.as_ref())) {
                self.effects.show(effect, order);
            }
        }
        Ok(())
    }

    /// Shows that something that stands on the stage breaks, `attacker` having struck it.
    pub(super) fn show_break(&mut self, obstacle: usize, attacker: UnitId) -> Result<(), BattleError> {
        let puff = self.rules.definition.effects.broken_obstacle.as_ref();
        let Some((puff, obstacle)) = puff.zip(self.obstacles().get(obstacle)) else {
            return Ok(());
        };
        let effect = known_effect(&self.rules.effects, puff.as_str())?;
        let order = EffectOrder {
            maker: attacker,
            frame: 0.0,
            place: obstacle.placement(1.0).translation.into(),
            axes: Mat3::IDENTITY,
            size: 1.0,
            anchor: None,
            points: Vec::new(),
        };
        self.effects.show(effect, order);
        Ok(())
    }

    /// Shows where a hit touches something.
    pub(super) fn show_hit(&mut self, hit: &FoundHit) -> Result<(), BattleError> {
        let contact = hit.report.contact;
        for change in &hit.alters {
            let change = self.rules.definition.shot_changes.get(change);
            if let Some(effect) = change.and_then(|change| change.effect.as_ref()) {
                self.show_on_struck(hit, effect.clone())?;
            }
        }
        // What makes no spark is not seen on what guards something either.
        let Some(spark) = hit.spark() else {
            return Ok(());
        };
        let rules = &self.rules.definition.effects;
        if hit.report.is_guarded {
            let owner = hit.report.victim.map(|victim| self.units[victim.0].profile());
            let effect = owner.and_then(|profile| profile.borg.guard_effect.as_ref());
            let effect = effect.or(rules.guard.as_ref());
            return effect
                .cloned()
                .map_or(Ok(()), |effect| self.show_on_struck(hit, effect));
        }
        if hit.report.is_withstood {
            let effect = rules.withstood.clone();
            return effect.map_or(Ok(()), |effect| self.show_on_struck(hit, effect));
        }
        let is_hidden = match hit.struck {
            Struck::Unit(unit) => self.units[unit.0].state().hides_spark,
            Struck::Thing(_) | Struck::Obstacle(_) | Struck::Decor(_) => false,
        };
        let Some(spark) = rules.sparks.get(spark).filter(|_| !is_hidden) else {
            return Ok(());
        };
        if !self.effects.takes_spark(hit.struck, rules.spark_ticks) {
            return Ok(());
        }
        let attacker = hit.report.attacker;
        let state = self.units[attacker.0].state();
        let (team, striker) = match hit.source {
            StrikeSource::Swing { .. } => (state.team, state.position),
            StrikeSource::Projectile(index) => {
                let projectile = &self.projectiles[index];
                (projectile.team(), projectile.position)
            }
        };
        let order = EffectOrder {
            maker: attacker,
            frame: team as f32,
            place: contact,
            axes: standing_towards(striker - contact),
            size: 1.0,
            anchor: None,
            points: Vec::new(),
        };
        let effect = known_effect(&self.rules.effects, spark.as_str())?;
        self.effects.show(effect, order);
        Ok(())
    }

    /// Shows an effect that stays on what a hit touches.
    fn show_on_struck(&mut self, hit: &FoundHit, effect: DefinitionId) -> Result<(), BattleError> {
        let anchor = StruckAnchor {
            struck: hit.struck,
            spot: hit.spot.clone(),
            contact: hit.report.contact,
        };
        let placement = struck_placement(&self.units, &self.projectiles, &anchor);
        // Nothing stays on what stands on the stage, which belongs to nobody.
        let Some((placement, owner)) = placement.zip(hit.report.victim) else {
            return Ok(());
        };
        let thing = self
            .projectiles
            .iter()
            .find(|projectile| hit.struck == Struck::Thing(projectile.number));
        let order = EffectOrder {
            maker: owner,
            frame: thing.map_or_else(
                || self.units[owner.0].state().team as f32,
                Projectile::colour_moment,
            ),
            place: placement.translation.into(),
            axes: Mat3::IDENTITY,
            size: hit.size,
            anchor: Some(EffectAnchor::Struck(anchor)),
            points: Vec::new(),
        };
        let effect = known_effect(&self.rules.effects, effect.as_str())?;
        self.effects.show(effect, order);
        Ok(())
    }

    /// Shows where what the units have shot leaves and what it meets.
    ///
    /// What lasts is made by the unit that has shot it, as long as its projectile goes on asking for it.
    pub(super) fn show_projectiles(&mut self) -> Result<(), BattleError> {
        let rules = &self.rules.definition.effects;
        for projectile in &mut self.projectiles {
            let sights = projectile.take_sights();
            let Some(definition) = projectile.definition() else {
                continue;
            };
            for sight in sights {
                let (effects, (place, axes, size)) = match &sight {
                    ProjectileSight::Leaving(placement) => {
                        let muzzle = definition.muzzle.and_then(|muzzle| rules.muzzles.get(muzzle));
                        ([muzzle.map(DefinitionId::as_str), None], unscaled(placement))
                    }
                    ProjectileSight::Shown { effect, .. }
                        if known_effect(&self.rules.effects, effect)?.1.lasts() =>
                    {
                        let unit = &mut self.units[projectile.owner.0];
                        unit.ask_effects(std::iter::once(effect.clone()));
                        continue;
                    }
                    ProjectileSight::Shown { effect, placement } => {
                        ([Some(effect.as_str()), None], unscaled(placement))
                    }
                    ProjectileSight::Wall { place, normal } => {
                        let mark = rules.wall_mark.as_ref().filter(|_| definition.marks_walls);
                        let effects =
                            [rules.wall.as_ref(), mark].map(|effect| effect.map(DefinitionId::as_str));
                        (effects, (*place, pointing_along(*normal), projectile.size()))
                    }
                };
                for effect in effects.into_iter().flatten() {
                    let effect = known_effect(&self.rules.effects, effect)?;
                    let offset = Vec3::from(effect.1.spot.offset) * size;
                    let order = EffectOrder {
                        maker: projectile.owner,
                        frame: projectile.team() as f32,
                        place: place + axes * offset,
                        axes,
                        size,
                        anchor: None,
                        points: Vec::new(),
                    };
                    self.effects.show(effect, order);
                }
            }
        }
        Ok(())
    }
}

type KnownEffect<'a> = (&'a DefinitionId, &'a Arc<EffectDefinition>);

fn known_effect<'a>(
    effects: &'a BTreeMap<DefinitionId, Arc<EffectDefinition>>,
    name: &str,
) -> Result<KnownEffect<'a>, BattleError> {
    name.parse()
        .ok()
        .and_then(|name: DefinitionId| effects.get_key_value(&name))
        .ok_or_else(|| BattleError::UnknownEffect {
            name: name.to_owned(),
        })
}

/// Where something that is struck is, if it is still there.
fn struck_placement(
    units: &[BattleUnit],
    projectiles: &[Projectile],
    anchor: &StruckAnchor,
) -> Option<Affine3A> {
    match anchor.struck {
        Struck::Unit(unit) => {
            let unit = units.get(unit.0).filter(|unit| unit.is_fighting())?;
            match &anchor.spot {
                StruckPart::Joint(joint) => Some(unit.pose().joint(*joint)),
                StruckPart::Shield(name) => {
                    let part = unit.profile().borg.parts.get(name)?;
                    unit.pose().shield(name, part)
                }
            }
        }
        Struck::Thing(number) => projectiles
            .iter()
            .find(|projectile| projectile.number == number && !projectile.is_gone())
            .map(Projectile::placement),
        Struck::Obstacle(_) | Struck::Decor(_) => None,
    }
}

/// Axes of something that stands and turns its Z axis along `way` as much as it can.
fn standing_towards(way: Vec3) -> Mat3 {
    way.with_y(0.0).try_normalize().map_or_else(
        || pointing_with_height(way.normalize_or(Vec3::Z), Vec3::X),
        pointing_along,
    )
}

/// The place, the axes and the size across its way of something with a transform.
fn unscaled(placement: &Affine3A) -> (Vec3, Mat3, f32) {
    let axes = Mat3::from(placement.matrix3);
    let size = axes.x_axis.length().max(axes.y_axis.length());
    let way = axes.z_axis.normalize_or(Vec3::Z);
    let height = axes.y_axis.normalize_or(Vec3::Y);
    (
        placement.translation.into(),
        pointing_with_height(way, height),
        size,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn something_stands_towards_a_striker_above_it() {
        let axes = standing_towards(Vec3::new(3.0, 50.0, 0.0));
        assert!(axes.y_axis.abs_diff_eq(Vec3::Y, 1e-6) && axes.z_axis.abs_diff_eq(Vec3::X, 1e-6));
        let axes = standing_towards(Vec3::Y);
        assert!(axes.y_axis.abs_diff_eq(Vec3::X, 1e-6) && axes.z_axis.abs_diff_eq(Vec3::Y, 1e-6));
    }

    #[test]
    fn a_transform_gives_its_axes_without_their_size() {
        let placement = Affine3A::from_scale_rotation_translation(
            Vec3::new(2.0, 3.0, 9.0),
            glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
            Vec3::ONE,
        );
        let (place, axes, size) = unscaled(&placement);
        assert_eq!(place, Vec3::ONE);
        assert!((size - 3.0).abs() < 1e-5);
        assert!(axes.z_axis.abs_diff_eq(Vec3::X, 1e-6), "{axes}");
    }
}
