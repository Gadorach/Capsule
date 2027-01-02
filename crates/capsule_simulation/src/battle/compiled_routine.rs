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
#[cfg(test)]
mod tests;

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
            "armour_parts" => Some((
                include_str!("../../../../content/definitions/routines/armour_parts.toml"),
                parts::appearing_armour,
            )),
            "floating_body" => Some((
                include_str!("../../../../content/definitions/routines/floating_body.toml"),
                floating,
            )),
            "drawn_weapons" => Some((
                include_str!("../../../../content/definitions/routines/drawn_weapons.toml"),
                parts::weapons,
            )),
            "kept_weapon" => Some((
                include_str!("../../../../content/definitions/routines/kept_weapon.toml"),
                kept_weapon,
            )),
            "usual_hand" => Some((
                include_str!("../../../../content/definitions/routines/usual_hand.toml"),
                parts::hand,
            )),
            "loaded_parts" => Some((
                include_str!("../../../../content/definitions/routines/loaded_parts.toml"),
                parts::loaded,
            )),
            "wire_walk" => Some((
                include_str!("../../../../content/definitions/routines/wire_walk.toml"),
                wire_walk,
            )),
            "swung_shield" => Some((
                include_str!("../../../../content/definitions/routines/swung_shield.toml"),
                raised_shield,
            )),
            "standing_double" => Some((
                include_str!("../../../../content/definitions/routines/standing_double.toml"),
                standing_double,
            )),
            "planted_wire" => Some((
                include_str!("../../../../content/definitions/routines/planted_wire.toml"),
                planted_wire,
            )),
            "ring_of_blades" => Some((
                include_str!("../../../../content/definitions/routines/ring_of_blades.toml"),
                parts::ring,
            )),
            "springing_returns" => Some((
                include_str!("../../../../content/definitions/routines/springing_returns.toml"),
                parts::returns,
            )),
            "springing_parts" => Some((
                include_str!("../../../../content/definitions/routines/springing_parts.toml"),
                parts::spring,
            )),
            "springing_sabres" => Some((
                include_str!("../../../../content/definitions/routines/springing_sabres.toml"),
                parts::sabres,
            )),
            "turning_joints" => Some((
                include_str!("../../../../content/definitions/routines/turning_joints.toml"),
                parts::fixed_joints,
            )),
            "turning_parts" => Some((
                include_str!("../../../../content/definitions/routines/turning_parts.toml"),
                parts::turn,
            )),
            "gliding_parts" => Some((
                include_str!("../../../../content/definitions/routines/gliding_parts.toml"),
                parts::glide,
            )),
            "swaying_parts" => Some((
                include_str!("../../../../content/definitions/routines/swaying_parts.toml"),
                parts::sway,
            )),
            "rolling_parts" => Some((
                include_str!("../../../../content/definitions/routines/rolling_parts.toml"),
                parts::treads,
            )),
            "settling_joint" => Some((
                include_str!("../../../../content/definitions/routines/settling_joint.toml"),
                parts::settle,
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

fn attacking(unit: &crate::unit::UnitState) -> bool {
    matches!(unit.body.stance.as_str(), "attacking" | "shooting" | "striking")
        || unit.upper.as_ref().is_some_and(|layer| !layer.action.is_empty())
}

// The throw uses the sequence mark and the previous guard state. At all
// other times the shield returns to its normal attachment.
fn raised_shield(scope: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    if scope.unit().layer().role.starts_with("special") {
        return None;
    }
    scope.remember("lowers_guard", Dynamic::FALSE);
    let changes = &mut scope.unit_mut().part_changes;
    if !changes.is_empty() {
        for (name, part) in &borg.parts {
            if part.extra.contains_key("swung") {
                changes.remove(name);
            }
        }
    }
    Some(())
}

// Let the script position the new double relative to the animated joint.
// Between summons keep its direction, or clear it when knocked into the air.
fn standing_double(scope: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    let rule = borg.extra.get("double")?;
    let unit = scope.unit();
    if unit.layer().role.starts_with(rule.get("attack")?.as_str()?) {
        return None;
    }
    let mut double = unit.double;
    if unit.body.stance == "hurt" && !unit.grounded {
        double = None;
    } else if let Some(copy) = &mut double {
        let distance = rule.get("distance")?.as_float()? as f32;
        copy.away = copy.away.normalize_or_zero() * distance * borg.body.scale;
        copy.opacity = 1.;
    }
    scope.remember("double_ticks", Dynamic::from_float(0.));
    scope.unit_mut().double = double;
    Some(())
}

// Between presses Wire Girl can only keep climbing an existing wire.
// The script handles firing, missed ammunition and calling the wire back.
fn wire_walk(scope: &mut UnitScope, _: &BorgDefinition) -> Option<()> {
    if scope.input().special_pressed {
        return None;
    }
    let has_wire = scope.unit().launched.iter().any(|name| name == "wire");
    let memory = scope.memory();
    let climbing = has_wire && memory.get("is_climbing")?.as_bool().ok()?;
    let wait = memory.get("wire_wait")?.as_int().ok()?.checked_sub(1)?.max(0);
    memory.get("recovery")?;
    scope.remember("has_wire", has_wire.into());
    scope.remember("asks_wire", Dynamic::FALSE);
    scope.remember("lays_wire", Dynamic::FALSE);
    scope.remember("is_climbing", climbing.into());
    scope.remember("wire_wait", wait.into());
    Some(())
}

// The special button can spend ammunition and change recovery. Leave those
// ticks to the script. Between presses, even a wire that's no longer in
// the air must update its cooldown and clear the previous throw.
fn planted_wire(scope: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    if scope.input().special_pressed {
        return None;
    }
    let unit = scope.unit();
    let attacks = attacking(unit);
    let memory = scope.memory();
    let wait = memory.get("wire_wait")?.as_float().ok()?;
    let left = if attacks {
        wait
    } else {
        (wait - unit.tempo).max(0.)
    };
    let shot = borg.extra.get("wire")?.get("shot")?.as_str()?;
    let throws = if unit.layer().role.starts_with("shot_charged") {
        let stage = memory.get("stage")?.as_map_ref().ok()?;
        let start = stage.get("start")?.as_map_ref().ok()?;
        let calls = start.get("calls")?;
        !calls.is_unit() && calls.as_immutable_string_ref().ok()?.as_str() == shot
    } else {
        false
    };
    let thrown = unit.launched.iter().any(|name| name == shot)
        && (memory.get("wire_is_thrown")?.as_bool().ok()? || throws);
    memory.get("recovery")?;
    scope.remember("wire_attacks", attacks.into());
    scope.remember("wire_left", left.into());
    scope.remember("wire_is_thrown", thrown.into());
    scope.remember("wire_is_asked", Dynamic::FALSE);
    scope.remember("wire_wait", left.into());
    scope.remember("wire_grows", Dynamic::FALSE);
    // The fire writer appends an order even for the empty name.
    scope
        .unit_mut()
        .shots
        .push(crate::unit::ShotOrder::now("".into()));
    Some(())
}

// Sequences can leave the previous weapon in place. The script remembers
// the resulting weapon separately for the body and for an upper action.
fn kept_weapon(scope: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    let rule = borg.extra.get("kept_weapon")?.as_table()?;
    let unit = scope.unit();
    let above = unit.upper.as_ref().is_some_and(|l| !l.action.is_empty());
    let layer = unit.layer();
    let sequence = layer.sequence.name.as_deref().unwrap_or("");
    let equipment = INT::from(layer.sequence.equipment);
    let weapon = INT::from(layer.sequence.weapon);
    let mut kept = scope.memory().get("kept_weapon")?.as_map_ref().ok()?.clone();
    let key = if above { "seen_above" } else { "seen" };
    let step = format!("{} {sequence} {equipment} {weapon}", layer.action);
    let fresh = kept.get(key)?.as_immutable_string_ref().ok()?.as_str() != step;
    let named = fresh
        && !rule
            .get("none")?
            .as_array()?
            .iter()
            .any(|n| n.as_integer() == Some(weapon));
    let mut held = kept.get("held")?.as_int().ok()?;
    *kept.get_mut("is_named")? = named.into();
    if named {
        *kept.get_mut("after")? = held.into();
        *kept.get_mut("equipment")? = equipment.into();
        held = weapon;
        if let Some(others) = rule.get("others") {
            for other in others.as_array()? {
                if other.get("weapon")?.as_integer()? == weapon
                    && other.get("equipment")?.as_integer()? == equipment
                {
                    held = other.get("number")?.as_integer()?;
                }
            }
        }
        *kept.get_mut("held")? = held.into();
    }
    if held != weapon {
        *kept.get_mut(key)? = format!("{} {sequence} {equipment} {held}", layer.action).into();
    } else if fresh {
        *kept.get_mut(key)? = step.into();
    }
    if !above {
        *kept.get_mut("seen_above")? = "".into();
    }
    scope.unit_mut().layer_mut().sequence.weapon = u32::try_from(held).ok()?;
    scope.remember("kept_weapon", kept.into());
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
