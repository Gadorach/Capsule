//! Read the current attack stage by reference. The script's local variables
//! otherwise clone large nested maps, including every possible stage exit.
use super::unit_updates::{difference, number};
use super::{AssignmentSource, UnitScope};
use capsule_content::definition::{DefinitionKind, action::Assignments};
use rhai::{Dynamic, INT, Map};
use std::sync::LazyLock;
mod motion;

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
    pub(super) fn copy_stage(self, s: &mut UnitScope, target: &str) -> Option<()> {
        match self {
            Self::Value(_) => return None,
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

#[derive(serde::Deserialize)]
struct Knockdown {
    enter: Assignments,
}

pub(super) fn reader(source: &AssignmentSource<'_>, name: &str, text: &str) -> Option<Read> {
    if source.definition.kind != DefinitionKind::Action {
        return None;
    }
    if source.part == "enter" && name == "memory.blow" {
        static DOWN: LazyLock<Option<Knockdown>> = LazyLock::new(|| {
            toml::from_str(include_str!(
                "../../../../content/definitions/actions/knockdown.toml"
            ))
            .ok()
        });
        return DOWN
            .as_ref()?
            .enter
            .0
            .iter()
            .any(|(key, expression)| key == name && expression == text)
            .then_some(Read::Value(blow));
    }
    if source.part != "tick" {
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
        "memory.way" => Read::Value(way),
        "memory.signs" => Read::Value(signs),
        "memory.speed" => Read::Value(motion::speed),
        "memory.next_climb" => Read::Value(motion::next_climb),
        "memory.pitch" => Read::Value(motion::pitch),
        "facing" => Read::Value(motion::facing),
        "acceleration" => Read::Value(motion::acceleration),
        "gravity" => Read::Value(motion::gravity),
        "memory.start_lift" => Read::Value(|s| {
            if flag(s.memory(), "begins")? {
                return None;
            }
            s.memory().get("start_lift").cloned()
        }),
        "memory.dashes" | "memory.shows_start" | "lets_go" => {
            Read::Value(|s| (!flag(s.memory(), "changes")?).then_some(Dynamic::FALSE))
        }
        "memory.takes_drive" => Read::Value(|s| (!flag(s.memory(), "is_fresh")?).then_some(Dynamic::FALSE)),
        "memory.first_sounds" => Read::Value(|s| {
            (!flag(s.memory(), "changes")?).then(|| {
                Dynamic::from_map(Map::from([
                    ("short".into(), Dynamic::UNIT),
                    ("held".into(), Dynamic::UNIT),
                ]))
            })
        }),
        "fire" => Read::Value(|s| {
            let m = s.memory();
            (!flag(m, "changes")?
                && !present(m, "trail")?
                && m.get("volley")?.as_array_ref().ok()?.is_empty())
            .then(|| Dynamic::from_array(Vec::new()))
        }),
        "camera" => Read::Value(|s| {
            (!flag(s.memory(), "changes")? && !s.unit().has_just_touched()).then_some(Dynamic::UNIT)
        }),
        "calls" | "stops_time" => Read::Value(|s| (!flag(s.memory(), "changes")?).then_some(Dynamic::UNIT)),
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

// A new knockdown can be requested on every tick of a ray. Read all four
// components directly, without materializing the report four times.
fn blow(s: &UnitScope) -> Option<Dynamic> {
    if flag(s.memory(), "is_thrown_again")? {
        return None;
    }
    let h = s.unit().hit.as_ref()?;
    Some(Dynamic::from_map(Map::from([
        ("heading".into(), h.heading.degrees().into()),
        ("rise".into(), h.rise.into()),
        ("side".into(), h.side.degrees().into()),
        ("across".into(), h.across.into()),
    ])))
}

fn signs(s: &UnitScope) -> Option<Dynamic> {
    let numbers = s.memory().get("numbers")?.as_map_ref().ok()?;
    let mut signs = Map::new();
    for (key, value) in numbers.iter() {
        let sign = if let Ok(n) = value.as_int() {
            n.signum()
        } else {
            let n = value.as_float().ok()?;
            if n > f32::EPSILON {
                1
            } else if n < -f32::EPSILON {
                -1
            } else {
                0
            }
        };
        let label = match sign {
            1 => "positive",
            -1 => "negative",
            _ => "none",
        };
        signs.insert(key.clone(), label.into());
    }
    Some(Dynamic::from_map(signs))
}

fn way(s: &UnitScope) -> Option<Dynamic> {
    let m = s.memory();
    if flag(m, "begins")? {
        return None;
    }
    let course = m.get("course")?.as_map_ref().ok()?;
    let start = course.get("start")?.as_map_ref().ok()?;
    let way = start.get("way")?.as_immutable_string_ref().ok()?;
    if !flag(m, "follows")? || way.as_str() == "range" {
        return m.get("range").cloned();
    }
    if way.as_str() != "target" || present(&start, "leap")? {
        return None;
    }
    m.get("distances")?.as_map_ref().ok()?.get("way").cloned()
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
            || flag(&e, "missed")? && unit.empty_ammunition.is_none()
        {
            continue;
        }
        // A held beam waits for its minimum duration and the animation
        // mark. Never select an exit here: the script handles ties, named
        // durations, previous-clip marks and any remaining conditions.
        if let Ok(ticks) = e.get("ticks")?.as_float()
            && difference(number(s, "extra_ticks")? + ticks, number(s, "stage_time")?) > f32::EPSILON
        {
            continue;
        }
        if !flag(&e, "before_clip")?
            && let Ok(wanted) = e.get("mark")?.as_immutable_string_ref()
            && matches!(wanted.as_str(), "positive" | "negative" | "none")
        {
            let signs = m.get("signs")?.as_map_ref().ok()?;
            let actual = signs.get("mark")?.as_immutable_string_ref().ok()?;
            if actual.as_str() != wanted.as_str() {
                continue;
            }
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
        Read::Stage.copy_stage(&mut s, "stage").unwrap();
        Read::LeftStage.copy_stage(&mut s, "left_stage").unwrap();
        s.remember("stage_number", 1_i64.into());
        Read::Stage.copy_stage(&mut s, "stage").unwrap();
        for (waiting, expected) in [(true, 10), (false, 11), (false, 11)] {
            s.remember("is_waiting", waiting.into());
            Read::Course.copy_stage(&mut s, "course").unwrap();
            assert_eq!(id(&s, "course"), expected);
        }
        s.remember("stage", Dynamic::UNIT);
        assert!(Read::LeftStage.copy_stage(&mut s, "left_stage").is_none());
        Read::Stage.copy_stage(&mut s, "stage").unwrap();
        assert_eq!(id(&s, "stage"), 11);
        s.remember("stages", stages(20));
        Read::Stage.copy_stage(&mut s, "stage").unwrap();
        Read::Course.copy_stage(&mut s, "course").unwrap();
        assert_eq!(id(&s, "course"), 21);
        s.memory_mut().insert("stages".into(), stages(30));
        Read::Stage.copy_stage(&mut s, "stage").unwrap();
        assert_eq!(id(&s, "stage"), 31);
    }
}
