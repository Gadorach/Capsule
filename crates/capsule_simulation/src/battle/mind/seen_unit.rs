use std::sync::Arc;

use glam::Vec3;
use rhai::serde::to_dynamic;
use rhai::{Dynamic, Engine, INT};

use super::scene::Scene;
use super::seen_thing::SeenThing;
use crate::battle::BattleUnit;
use crate::contact::ConvexVolume;
use crate::script::register_read_fields;
use crate::unit::{Struck, UnitId, UnitState, unit_fields};

/// A unit of the battle, as the minds see it.
///
/// The scripts read in it everything the expressions of the rules read in a unit.
#[derive(Debug, Clone)]
pub(super) struct SeenUnit {
    scene: Arc<Scene>,
    index: usize,
}

impl SeenUnit {
    /// The unit with an identifier.
    pub(super) fn new(scene: &Arc<Scene>, id: UnitId) -> Self {
        Self {
            scene: Arc::clone(scene),
            index: id.0,
        }
    }

    /// Every unit that has not left.
    pub(super) fn all(scene: &Arc<Scene>) -> impl Iterator<Item = Self> {
        let units = scene.units.iter().enumerate();
        units
            .filter(|(_, unit)| !unit.state().is_gone)
            .map(|(index, _)| Self::new(scene, UnitId(index)))
    }

    fn unit(&self) -> &BattleUnit {
        &self.scene.units[self.index]
    }

    pub(super) fn targetable(unit: &BattleUnit) -> bool {
        unit.is_fighting() && !unit.state().is_safe() && !unit.profile().borg.escapes_minds
    }

    /// Whether a straight line goes through a part that can be hit.
    fn crosses(&mut self, from: Vec3, to: Vec3) -> bool {
        let line = ConvexVolume::segment(from, to);
        let parts = self.unit().hurt_volumes();
        parts.iter().any(|part| part.contact(&line).is_some())
    }

    /// Whether the unit has received a hit in the last tick.
    fn was_hit(&self) -> bool {
        let me = Some(UnitId(self.index));
        self.scene.hits.iter().any(|hit| hit.victim == me)
    }

    /// The units it has hit in the last tick.
    fn victims(&self) -> Vec<Self> {
        let hits = self.scene.hits.iter();
        hits.filter(|hit| hit.attacker.0 == self.index)
            .filter_map(|hit| Some(Self::new(&self.scene, hit.victim?)))
            .collect()
    }

    /// Whether what the whole body does is the action of a role.
    fn does(&mut self, role: &str) -> bool {
        let unit = self.unit();
        let action = unit.profile().borg.actions.get(role);
        action.is_some_and(|action| action.as_str() == unit.state().body.action.as_str())
    }

    /// Whether the borg has an action for a role.
    fn can(&mut self, role: &str) -> bool {
        self.unit().profile().borg.actions.contains_key(role)
    }

    /// A value the scripts of the rules keep for the unit, or nothing.
    fn memory(&mut self, name: &str) -> Dynamic {
        self.unit().memory(name).cloned().unwrap_or_default()
    }

    /// What its definition says under a name for its borg alone, or nothing.
    fn extra(&mut self, name: &str) -> Dynamic {
        let value = self.unit().profile().borg.extra.get(name);
        value.and_then(|value| to_dynamic(value).ok()).unwrap_or_default()
    }

    /// What it aims at: a unit, something that one has shot, or nothing.
    fn target(&self) -> Dynamic {
        let target = self.unit().state().target;
        match target.map(|target| target.what) {
            Some(Struck::Unit(unit)) => Dynamic::from(Self::new(&self.scene, unit)),
            Some(Struck::Thing(number)) => {
                SeenThing::with_number(&self.scene, number).map_or(Dynamic::UNIT, Dynamic::from)
            }
            Some(Struck::Obstacle(_) | Struck::Decor(_)) | None => Dynamic::UNIT,
        }
    }

    /// Lets the scripts read the units.
    pub(super) fn register(engine: &mut Engine) {
        register_read_fields::<Self, UnitState>(engine, unit_fields());
        engine
            .register_type_with_name::<Self>("SeenUnit")
            .register_get("id", |unit: &mut Self| unit.index as INT)
            .register_get("is_player", |unit: &mut Self| unit.unit().spawn().mind.is_none())
            .register_get("is_fighting", |unit: &mut Self| unit.unit().is_fighting())
            .register_get("refusals", |unit: &mut Self| {
                to_dynamic(&unit.unit().spawn().orders.refusals)
            })
            .register_get("is_marked", |unit: &mut Self| unit.scene.marks[unit.index])
            .register_get("position", |unit: &mut Self| -> Vec3 {
                unit.unit().state().position
            })
            .register_get("feet", |unit: &mut Self| -> Vec3 { unit.unit().state().feet() })
            .register_get("centre", |unit: &mut Self| -> Vec3 {
                let unit = unit.unit();
                unit.state().position + Vec3::Y * unit.profile().borg.body.centre_height
            })
            .register_get("height", |unit: &mut Self| unit.unit().profile().borg.body.height)
            .register_get("target_point", |unit: &mut Self| -> Vec3 {
                unit.unit().target_point()
            })
            .register_get("target", |unit: &mut Self| unit.target())
            .register_get("is_targetable", |unit: &mut Self| Self::targetable(unit.unit()))
            .register_get("was_hit", |unit: &mut Self| unit.was_hit())
            .register_get("victims", |unit: &mut Self| -> rhai::Array {
                unit.victims().into_iter().map(Dynamic::from).collect()
            })
            .register_get("touched_units", |unit: &mut Self| -> rhai::Array {
                let touched = unit.unit().state().touched_units.iter();
                touched
                    .map(|&other| Dynamic::from(Self::new(&unit.scene, other)))
                    .collect()
            })
            .register_get("touches_obstacle", |unit: &mut Self| {
                unit.unit().state().touches_obstacle
            })
            .register_get("touches_wall", |unit: &mut Self| unit.unit().state().touches_wall)
            .register_get("touches_ceiling", |unit: &mut Self| {
                unit.unit().state().touches_ceiling
            })
            .register_fn("crosses", Self::crosses)
            .register_fn("does", Self::does)
            .register_fn("can", Self::can)
            .register_fn("extra", Self::extra)
            .register_fn("memory", Self::memory);
    }
}

impl AsRef<UnitState> for SeenUnit {
    fn as_ref(&self) -> &UnitState {
        self.unit().state()
    }
}
