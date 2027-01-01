//! Read the current attack stage by reference. The script's local variables
//! otherwise clone large nested maps, including every possible stage exit.
use super::{AssignmentSource, UnitScope};
use capsule_content::definition::{DefinitionKind, action::Assignments};
use rhai::{Dynamic, INT, Map};
use std::sync::LazyLock;

#[derive(Clone, Copy)]
pub(super) enum Read {
    Value(fn(&UnitScope) -> Option<Dynamic>),
    Stage,
    LeftStage,
    Course,
}

// A stage is a large nested map. The memory visible to Rhai still contains
// independent values; these indices only prove when a copy is already current.
#[derive(Clone, Default)]
pub(super) struct Copies {
    stage: Option<usize>,
    left: Option<usize>,
    course: Option<usize>,
}

impl Copies {
    pub(super) fn invalidate(&mut self, name: &str) {
        match name {
            "stages" => *self = Self::default(),
            "stage" => self.stage = None,
            "left_stage" => self.left = None,
            "course" => self.course = None,
            _ => {}
        }
    }
}

impl Read {
    pub(super) fn apply(self, s: &mut UnitScope, target: &str) -> Option<()> {
        match self {
            Self::Value(read) => s.remember(target, read(s)?),
            Self::Stage => {
                let index = usize::try_from(s.memory().get("stage_number")?.as_int().ok()?).ok()?;
                if s.stages.stage != Some(index) {
                    s.remember(target, stage(s, index)?);
                    s.stages.stage = Some(index);
                }
            }
            Self::LeftStage => {
                let index = s.stages.stage?;
                if s.stages.left != Some(index) {
                    s.remember(target, s.memory().get("stage")?.clone());
                    s.stages.left = Some(index);
                }
            }
            Self::Course => {
                let (source, index) = if flag(s.memory(), "is_waiting")? {
                    ("left_stage", s.stages.left?)
                } else {
                    ("stage", s.stages.stage?)
                };
                if s.stages.course != Some(index) {
                    s.remember(target, s.memory().get(source)?.clone());
                    s.stages.course = Some(index);
                }
            }
        }
        Some(())
    }
}

#[derive(serde::Deserialize)]
struct Plan {
    tick: Assignments,
}

pub(super) fn reader(source: &AssignmentSource<'_>, name: &str, text: &str) -> Option<Read> {
    if source.definition.kind != DefinitionKind::Action || source.part != "tick" {
        return None;
    }
    let read: Read = match name {
        "memory.glides_first" => Read::Value(glides_first),
        "memory.stage_number" => Read::Value(stage_number),
        "memory.stage" => Read::Stage,
        "memory.left_stage" => Read::LeftStage,
        "memory.course" => Read::Course,
        "memory.is_late" => Read::Value(is_late),
        "memory.way_out" => Read::Value(way_out),
        _ => return None,
    };
    static PLAN: LazyLock<Option<Plan>> = LazyLock::new(|| {
        toml::from_str(include_str!(
            "../../../../content/definitions/actions/planned_strike.toml"
        ))
        .ok()
    });
    PLAN.as_ref()?
        .tick
        .0
        .iter()
        .any(|(key, expression)| key == name && expression == text)
        .then_some(read)
}

fn flag(map: &Map, name: &str) -> Option<bool> {
    map.get(name)?.as_bool().ok()
}
fn present(map: &Map, name: &str) -> Option<bool> {
    Some(!map.get(name)?.is_unit())
}

fn glides_first(s: &UnitScope) -> Option<Dynamic> {
    let stage = s.memory().get("stage")?.as_map_ref().ok()?;
    if s.unit().layer().ticks == 0
        || stage.get("glide")?.as_float().ok()?.abs() <= f32::EPSILON
        || present(&*stage.get("start")?.as_map_ref().ok()?, "fires")?
    {
        return Some(Dynamic::FALSE);
    }
    let exits = stage.get("exits")?.as_array_ref().ok()?;
    for exit in exits.iter() {
        if flag(&*exit.as_map_ref().ok()?, "aimed")? {
            return None;
        }
    }
    Some(Dynamic::FALSE)
}

fn stage_number(s: &UnitScope) -> Option<Dynamic> {
    let m = s.memory();
    let current = m.get("stage_number")?.as_int().ok()?;
    if s.unit().layer().ticks == 0 || !flag(m, "changes")? {
        return Some(current.into());
    }
    let exit = m.get("way_out")?.as_map_ref().ok()?;
    let names = exit.get("to")?.as_array_ref().ok()?;
    if names.is_empty() {
        return Some(current.checked_add(1)?.into());
    }
    let index = ((s.unit().chance * names.len() as f32) as usize).min(names.len() - 1);
    let name = names[index].as_immutable_string_ref().ok()?;
    let stages = m.get("stages")?.as_array_ref().ok()?;
    // As in the script, the last matching name wins.
    for (i, stage) in stages.iter().enumerate().rev() {
        let entry = stage.as_map_ref().ok()?;
        let candidate = entry.get("name")?;
        if !candidate.is_unit() && candidate.as_immutable_string_ref().ok()?.as_str() == name.as_str() {
            return Some(Dynamic::from_int(i as INT));
        }
    }
    Some(Dynamic::UNIT)
}

fn stage(s: &UnitScope, number: usize) -> Option<Dynamic> {
    let m = s.memory();
    let stages = m.get("stages")?.as_array_ref().ok()?;
    let stage = stages.get(number)?;
    // Let the script merge inherited stages.
    (!present(&*stage.as_map_ref().ok()?, "like")?).then(|| stage.clone())
}

// Return no exit only when every exit is definitely blocked. As soon as a
// candidate needs more tests, the original script selects it in priority order.
fn way_out(s: &UnitScope) -> Option<Dynamic> {
    let m = s.memory();
    let unit = s.unit();
    if unit.layer().ticks == 0 && !flag(m, "leaves_at_once")? {
        return Some(Dynamic::UNIT);
    }
    let stage = m.get("stage")?.as_map_ref().ok()?;
    let exits = stage.get("exits")?.as_array_ref().ok()?;
    for exit in exits.iter() {
        let e = exit.as_map_ref().ok()?;
        if flag(&e, "held")? && !flag(m, "is_held")?
            || flag(&e, "released")? && flag(m, "is_held")?
            || flag(&e, "reloaded")? && m.get("reload")?.as_float().ok()? > f32::EPSILON
            || flag(&e, "pressed")? && !flag(m, "hears")?
            || flag(&e, "attacks")? && !s.input().attack_pressed
            || flag(&e, "landed")? && !unit.grounded
            || flag(&e, "airborne")? && unit.grounded
            || flag(&e, "finished")? && !flag(m, "is_over")?
            || flag(&e, "struck")? && !flag(m, "has_struck_before")?
        {
            continue;
        }
        return None;
    }
    Some(Dynamic::UNIT)
}

fn is_late(s: &UnitScope) -> Option<Dynamic> {
    let m = s.memory();
    let exit = m.get("way_out")?;
    if exit.is_unit() || s.unit().layer().ticks == 0 {
        return Some(flag(m, "is_late")?.into());
    }
    let e = exit.as_map_ref().ok()?;
    if flag(&e, "is_seen_at_once")? {
        return Some(Dynamic::FALSE);
    }
    // Clip and position conditions depend on the previous tick's marks.
    if [
        "mark",
        "link",
        "finished_ticks",
        "loops",
        "drive",
        "reach",
        "gap",
        "within",
        "speed",
        "vertical_speed",
    ]
    .iter()
    .any(|key| !e.get(*key).is_some_and(Dynamic::is_unit))
    {
        return None;
    }
    for key in [
        "finished", "looped", "repeated", "touched", "pressed", "aimed", "landed", "airborne", "descends",
        "blocked",
    ] {
        if flag(&e, key)? {
            return None;
        }
    }
    if flag(m, "is_late")? {
        return Some(Dynamic::TRUE);
    }
    if flag(m, "is_opening")? && present(&e, "ticks")? {
        return None;
    }
    for (key, value) in e.iter() {
        if matches!(
            key.as_str(),
            "to" | "over" | "stops" | "levels" | "effects" | "recovery"
        ) {
            continue;
        }
        if value.is_unit()
            || value.as_bool() == Ok(false)
            || value.as_int() == Ok(0)
            || value.as_array_ref().is_ok_and(|a| a.is_empty())
        {
            continue;
        }
        if value.is_float() || value.is_map() {
            return None;
        }
        return Some(Dynamic::FALSE);
    }
    Some(Dynamic::TRUE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{script::ScriptEngine, unit::UnitState};

    #[test]
    fn stage_copies_follow_transitions_and_external_writes() {
        let engine = ScriptEngine::new();
        let mut s = UnitScope::new(&engine, UnitState::default(), Dynamic::UNIT, Dynamic::UNIT);
        let stages = |n: INT| {
            Dynamic::from_array(
                [n, n + 1]
                    .map(|id| {
                        Dynamic::from_map(Map::from([
                            ("like".into(), Dynamic::UNIT),
                            ("id".into(), id.into()),
                        ]))
                    })
                    .into(),
            )
        };
        let id = |s: &UnitScope, key: &str| s.memory()[key].as_map_ref().unwrap()["id"].as_int().unwrap();
        s.remember("stages", stages(10));
        s.remember("stage_number", 0_i64.into());
        Read::Stage.apply(&mut s, "stage").unwrap();
        Read::LeftStage.apply(&mut s, "left_stage").unwrap();
        s.remember("stage_number", 1_i64.into());
        Read::Stage.apply(&mut s, "stage").unwrap();
        for (waiting, expected) in [(true, 10), (false, 11), (false, 11)] {
            s.remember("is_waiting", waiting.into());
            Read::Course.apply(&mut s, "course").unwrap();
            assert_eq!(id(&s, "course"), expected);
        }
        s.remember("stage", Dynamic::UNIT);
        assert!(Read::LeftStage.apply(&mut s, "left_stage").is_none());
        Read::Stage.apply(&mut s, "stage").unwrap();
        assert_eq!(id(&s, "stage"), 11);
        s.remember("stages", stages(20));
        Read::Stage.apply(&mut s, "stage").unwrap();
        Read::Course.apply(&mut s, "course").unwrap();
        assert_eq!(id(&s, "course"), 21);
        s.memory_mut().insert("stages".into(), stages(30));
        Read::Stage.apply(&mut s, "stage").unwrap();
        assert_eq!(id(&s, "stage"), 31);
    }
}
