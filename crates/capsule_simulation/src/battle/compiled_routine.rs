use capsule_content::definition::action::Assignments;
use capsule_content::definition::borg::BorgDefinition;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::{DefinitionKind, RoutineDefinition};
use capsule_content::layer::DefinitionKey;

use crate::script::{
    AssignmentList, AssignmentSource, AssignmentSubject, ScriptEngine, ScriptError, UnitScope,
};
use crate::unit::PartChange;
use rhai::{Dynamic, INT};
mod parts;

type Update = fn(&mut UnitScope, &BorgDefinition) -> Option<()>;

/// Something a borg does all the time besides its actions, ready to run.
pub(super) struct CompiledRoutine {
    /// What changes for a unit that gets the borg.
    pub(super) start: AssignmentList,
    /// What changes at every tick.
    tick: AssignmentList,
    update: Option<Update>,
}

// Routines are written into the battle digest. Only include the scripts,
// regardless of which evaluator is used.
impl std::fmt::Debug for CompiledRoutine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CompiledRoutine")
            .field("start", &self.start)
            .field("tick", &self.tick)
            .finish()
    }
}

impl CompiledRoutine {
    /// Compiles a routine.
    pub(super) fn compile(
        engine: &ScriptEngine,
        id: &DefinitionId,
        routine: &RoutineDefinition,
    ) -> Result<Self, ScriptError> {
        let key = DefinitionKey {
            kind: DefinitionKind::Routine,
            id: id.clone(),
        };
        let assignments = |assignments: &Assignments, part| {
            let source = AssignmentSource {
                definition: &key,
                part,
                subject: AssignmentSubject::Unit,
            };
            AssignmentList::compile(engine, &source, assignments)
        };
        let stock: Option<(&str, Update)> = match id.as_str() {
            "floating_body" => Some((
                include_str!("../../../../content/definitions/routines/floating_body.toml"),
                floating,
            )),
            "drawn_weapons" => Some((
                include_str!("../../../../content/definitions/routines/drawn_weapons.toml"),
                weapons,
            )),
            "springing_parts" => Some((
                include_str!("../../../../content/definitions/routines/springing_parts.toml"),
                parts::spring,
            )),
            "turning_parts" => Some((
                include_str!("../../../../content/definitions/routines/turning_parts.toml"),
                parts::turn,
            )),
            "gliding_parts" => Some((
                include_str!("../../../../content/definitions/routines/gliding_parts.toml"),
                parts::glide,
            )),
            _ => None,
        };
        let update = stock.and_then(|(text, update)| {
            (toml::from_str::<RoutineDefinition>(text).ok()?.eq(routine)).then_some(update)
        });
        Ok(Self {
            start: assignments(&routine.start, "start")?,
            tick: assignments(&routine.tick, "tick")?,
            update,
        })
    }

    pub(super) fn follow(
        &self,
        engine: &ScriptEngine,
        scope: &mut UnitScope,
        borg: &BorgDefinition,
    ) -> Result<(), ScriptError> {
        if engine.native_updates && self.update.is_some_and(|f| f(scope, borg).is_some()) {
            return Ok(());
        }
        self.tick.apply(engine, scope)
    }
}

// Most weapons only switch attachment points. Rotating parts need the
// original turn tables, so check the entire model before making any changes.
fn weapons(scope: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    if borg.parts.values().any(|part| part.extra.contains_key("turns")) {
        return None;
    }
    let unit = scope.unit_mut();
    let weapon = unit.layer().sequence.weapon;
    let mirrored = unit.layer().animation.is_mirrored;
    for (name, part) in &borg.parts {
        if part.places.is_empty() {
            continue;
        }
        // The last matching place wins, as in the ordered Rhai map.
        let other = part.places.values().rev().find(|place| {
            let weapons = if mirrored {
                place.mirrored_weapons.as_ref().unwrap_or(&place.weapons)
            } else {
                &place.weapons
            };
            weapons.contains(&weapon)
        });
        let change = PartChange {
            joint: Some(other.map_or(part.joint, |p| p.joint)),
            translation: Some(other.map_or(part.translation, |p| p.translation).into()),
            rotation: Some(other.map_or(part.rotation, |p| p.rotation).into()),
            ..PartChange::default()
        };
        if let Some(slot) = unit.part_changes.get_mut(name) {
            *slot = change;
        } else {
            unit.part_changes.insert(name.clone(), change);
        }
    }
    Some(())
}

fn floating(scope: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    let rule = borg.extra.get("floating")?.as_table()?;
    let value = |key: &str| Some(rule.get(key)?.as_float()? as f32);
    let height = value("height")?;
    let mut state = scope.memory().get("floating")?.clone();
    let mut wave = 0.;
    if rule.contains_key("swing") {
        let unit = scope.unit();
        let layer = unit.layer();
        let mut m = state.as_map_mut().ok()?;
        let mut angle = m.get("angle")?.as_float().ok()?;
        let mut share = m.get("share")?.as_float().ok()?;
        let mut bobs = true;
        if let Some(roles) = rule.get("roles") {
            bobs = roles
                .as_array()?
                .iter()
                .any(|role| role.as_str() == Some(layer.role.as_str()));
        }
        if let Some(still) = rule.get("still") {
            let number = INT::from(layer.sequence.equipment);
            let still = still.as_integer()?;
            bobs = number != 0 && number != still;
            if m.get("number")?.as_int().ok()? != number {
                *m.get_mut("number")? = number.into();
                angle = 0.;
            }
            if number == still {
                share = 0.;
            }
        }
        let gain = value("gain")? * unit.tempo;
        if bobs {
            share = (share + gain).min(1.);
            angle = (angle + value("turn")? * unit.tempo) % 360.;
        } else {
            share = (share - gain).max(0.);
        }
        wave = value("swing")? * share * libm::sinf(angle.to_radians());
        *m.get_mut("angle")? = Dynamic::from_float(angle);
        *m.get_mut("share")? = Dynamic::from_float(share);
    }
    scope.remember("floating", state);
    scope.unit_mut().joint_shifts.entry(1).or_default().y = height + wave;
    Some(())
}
