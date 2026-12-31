use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::effect::EffectDefinition;
use fastrand::Rng;
use glam::Vec3;
use rhai::ImmutableString;

use super::{Anchored, EffectOrder, EffectPace, ShownEffect};
use crate::unit::{Struck, UnitId};

/// Everything that is only seen in a battle.
#[derive(Debug)]
pub(in crate::battle) struct BattleEffects {
    shown: Vec<ShownEffect>,
    /// Ticks before another spark appears on each thing that is struck.
    rests: BTreeMap<Struck, u32>,
    /// How the lights change with those that have appeared since this was last asked.
    light_fades: Vec<DefinitionId>,
    chance: Rng,
}

impl BattleEffects {
    /// Effects whose turns are drawn from a number.
    pub(in crate::battle) fn new(seed: u64) -> Self {
        Self {
            shown: Vec::new(),
            rests: BTreeMap::new(),
            light_fades: Vec::new(),
            chance: Rng::with_seed(seed),
        }
    }

    /// Those that are seen now.
    pub(in crate::battle) fn shown(&self) -> &[ShownEffect] {
        &self.shown
    }

    /// Lets a tick pass for what has been struck.
    pub(in crate::battle) fn rest(&mut self) {
        self.rests.retain(|_, ticks| {
            *ticks = ticks.saturating_sub(1);
            *ticks > 0
        });
    }

    /// Lets a tick pass, `pace` telling how each effect goes on, or nothing for one that stands still.
    pub(in crate::battle) fn advance(&mut self, pace: impl Fn(&ShownEffect) -> Option<EffectPace>) {
        let chance = &mut self.chance;
        self.shown.retain_mut(|effect| {
            effect.settle();
            let pace = pace(effect);
            pace.is_none_or(|pace| effect.advance(pace, chance))
        });
    }

    /// Ends what has fallen on the stage, `floor` giving the height of its floor at a place, seen from a height.
    pub(in crate::battle) fn land(&mut self, floor: impl Fn(Vec3, f32) -> f32) {
        for effect in &mut self.shown {
            effect.land(&floor);
        }
    }

    /// Whether a unit makes an effect that is still seen.
    pub(in crate::battle) fn shows(&self, maker: UnitId, id: &str) -> bool {
        let mut shown = self.shown.iter();
        shown.any(|effect| effect.maker == maker && effect.is_made() && effect.id.as_str() == id)
    }

    /// Ends what is only seen as long as a unit makes it, but for what it still does.
    pub(in crate::battle) fn end_abandoned(&mut self, maker: UnitId, made: &[ImmutableString]) {
        self.shown.retain_mut(|effect| {
            let is_abandoned = effect.maker == maker
                && effect.definition.lasts()
                && !(effect.is_made() && made.iter().any(|name| name.as_str() == effect.id.as_str()));
            !is_abandoned || effect.abandon()
        });
    }

    /// Moves those that stay on something, which go with it when `find` finds it no more.
    pub(in crate::battle) fn follow(&mut self, find: impl Fn(&ShownEffect) -> Option<Anchored>) {
        self.shown.retain_mut(|effect| {
            if effect.anchor.is_none() {
                return true;
            }
            let found = find(effect);
            if let Some(found) = &found {
                effect.follow(found);
            }
            found.is_some()
        });
    }

    /// Makes an effect appear.
    pub(in crate::battle) fn show(
        &mut self,
        (id, definition): (&DefinitionId, &Arc<EffectDefinition>),
        order: EffectOrder,
    ) {
        let is_like = |effect: &&ShownEffect| effect.id == *id;
        if definition
            .at_most
            .is_some_and(|most| self.shown.iter().filter(is_like).count() >= most)
            && let Some(oldest) = self.shown.iter().position(|effect| effect.id == *id)
        {
            self.shown.remove(oldest);
        }
        self.light_fades.extend(definition.light_fade.clone());
        let definition = Arc::clone(definition);
        self.shown
            .push(ShownEffect::new(id.clone(), definition, order, &mut self.chance));
    }

    /// Takes how the lights change with those that have appeared since the last call.
    pub(in crate::battle) fn take_light_fades(&mut self) -> Vec<DefinitionId> {
        std::mem::take(&mut self.light_fades)
    }

    /// Tells whether a spark can appear on something, which then has none for some ticks.
    pub(in crate::battle) fn takes_spark(&mut self, struck: Struck, rest: u32) -> bool {
        let is_rested = !self.rests.contains_key(&struck);
        if is_rested {
            self.rests.insert(struck, rest);
        }
        is_rested
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::effect::{EffectGather, EffectPiece};
    use glam::{Affine3A, Mat3, Vec3};

    use super::*;
    use crate::battle::effect::{EffectAnchor, StruckAnchor};
    use crate::battle::strike::StruckPart;

    fn order(place: Vec3) -> EffectOrder {
        EffectOrder {
            maker: UnitId(0),
            frame: 0.0,
            place,
            axes: Mat3::IDENTITY,
            size: 1.0,
            anchor: None,
            points: Vec::new(),
        }
    }

    fn definition(definition: EffectDefinition) -> (DefinitionId, Arc<EffectDefinition>) {
        let pieces = vec![EffectPiece {
            ticks: Some(4),
            ..EffectPiece::default()
        }];
        let id = "flash".parse().unwrap();
        (id, Arc::new(EffectDefinition { pieces, ..definition }))
    }

    #[test]
    fn an_effect_goes_at_the_pace_it_is_given() {
        let ticks = |pace| {
            let mut effects = BattleEffects::new(1);
            let (id, definition) = definition(EffectDefinition::default());
            effects.show((&id, &definition), order(Vec3::ZERO));
            let ticks = (0..20).take_while(|_| {
                effects.advance(|_| Some(EffectPace::of(pace)));
                !effects.shown().is_empty()
            });
            ticks.count()
        };
        assert_eq!((ticks(1.0), ticks(0.5)), (3, 7));
    }

    #[test]
    fn what_lasts_is_seen_as_long_as_its_unit_makes_it() {
        let mut effects = BattleEffects::new(1);
        let id = "glints".parse().unwrap();
        let lasting = EffectDefinition {
            pieces: vec![EffectPiece::default()],
            ..EffectDefinition::default()
        };
        assert!(lasting.lasts());
        effects.show((&id, &Arc::new(lasting)), order(Vec3::ZERO));
        for _ in 0..20 {
            effects.advance(|_| Some(EffectPace::of(1.0)));
        }
        effects.end_abandoned(UnitId(0), &["glints".into()]);
        assert!(effects.shows(UnitId(0), "glints") && !effects.shows(UnitId(1), "glints"));
        effects.end_abandoned(UnitId(0), &[]);
        assert!(effects.shown().is_empty());
    }

    #[test]
    fn what_rushes_to_an_effect_can_end_its_way_once_nothing_makes_it() {
        let mut effects = BattleEffects::new(1);
        let id = "gathering".parse().unwrap();
        let gather = EffectGather {
            count: 3,
            first_distances: [10.0; 2],
            distances: [10.0; 2],
            speed: 4.0,
            finishes: true,
            ..EffectGather::default()
        };
        let gathering = Arc::new(EffectDefinition {
            gathers: vec![gather],
            light_fade: Some("dark".parse().unwrap()),
            ..EffectDefinition::default()
        });
        effects.show((&id, &gathering), order(Vec3::ZERO));
        effects.end_abandoned(UnitId(0), &[]);
        assert!(effects.shown().len() == 1 && !effects.shows(UnitId(0), "gathering"));
        for _ in 0..3 {
            effects.advance(|_| Some(EffectPace::of(1.0)));
        }
        assert!(effects.shown().is_empty());
        assert_eq!(effects.take_light_fades().len(), 1);
        assert!(effects.take_light_fades().is_empty());
    }

    #[test]
    fn an_effect_can_stand_still() {
        let mut effects = BattleEffects::new(1);
        let (id, definition) = definition(EffectDefinition::default());
        effects.show((&id, &definition), order(Vec3::ZERO));
        for _ in 0..20 {
            effects.advance(|_| None);
        }
        assert_eq!(effects.shown().len(), 1);
    }

    #[test]
    fn the_oldest_effect_goes_when_there_are_too_many() {
        let mut effects = BattleEffects::new(1);
        let (id, definition) = definition(EffectDefinition {
            at_most: Some(2),
            ..EffectDefinition::default()
        });
        for place in [Vec3::X, Vec3::Y, Vec3::Z] {
            effects.show((&id, &definition), order(place));
        }
        assert_eq!(effects.shown().len(), 2);
    }

    #[test]
    fn an_effect_goes_with_what_it_follows() {
        let mut effects = BattleEffects::new(1);
        let (id, definition) = definition(EffectDefinition::default());
        let anchor = EffectAnchor::Struck(StruckAnchor {
            struck: Struck::Thing(4),
            spot: StruckPart::Joint(None),
            contact: Vec3::X,
        });
        let order = EffectOrder {
            anchor: Some(anchor),
            ..order(Vec3::ZERO)
        };
        effects.show((&id, &definition), order);
        effects.follow(|_| Some(Anchored::Struck(Affine3A::IDENTITY)));
        assert_eq!(effects.shown().len(), 1);
        effects.follow(|_| None);
        assert!(effects.shown().is_empty());
    }

    #[test]
    fn a_thing_that_is_struck_again_at_once_makes_no_spark() {
        let mut effects = BattleEffects::new(1);
        let struck = Struck::Unit(UnitId(3));
        assert!(effects.takes_spark(struck, 2));
        assert!(!effects.takes_spark(struck, 2));
        assert!(effects.takes_spark(Struck::Thing(3), 2));
        effects.rest();
        assert!(!effects.takes_spark(struck, 2));
        effects.rest();
        assert!(effects.takes_spark(struck, 2));
    }
}
