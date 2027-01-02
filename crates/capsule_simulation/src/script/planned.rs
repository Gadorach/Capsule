//! Read the current attack stage by reference. The script's local variables
//! otherwise clone large nested maps, including every possible stage exit.
use super::unit_updates::{difference, number};
use super::{AssignmentSource, UnitScope};
use capsule_content::definition::{DefinitionKind, action::Assignments};
use glam::Vec3Swizzles;
use rhai::{Dynamic, INT, Map};
use std::sync::LazyLock;
mod entry;
mod motion;
mod progress;

#[derive(Clone, Copy)]
pub(super) enum Read {
    Value(fn(&UnitScope) -> Option<Dynamic>),
    Plan,
    Stages,
    InitialStage,
    InitialCourse,
    KeepEntry,
    Stage,
    LeftStage,
    Course,
}

// A stage is a large nested map. The memory visible to Rhai still contains
// independent values; these indices only prove when a copy is already current.
#[derive(Clone, Default)]
pub(super) struct Copies {
    plan: Option<(rhai::ImmutableString, bool)>,
    stages_match_plan: bool,
    stage: Option<usize>,
    left: Option<usize>,
    course: Option<usize>,
}

impl Copies {
    pub(super) fn invalidate(&mut self, name: &str) {
        match name {
            "plan" => {
                self.plan = None;
                self.stages_match_plan = false;
            }
            "stages" => {
                self.stages_match_plan = false;
                self.stage = None;
                self.left = None;
                self.course = None;
            }
            "stage" => self.stage = None,
            "left_stage" => self.left = None,
            "course" => self.course = None,
            _ => {}
        }
    }
}

impl Read {
    // Remember provenance only after the original script has successfully
    // assigned a plan or its stages. All other writes invalidate it.
    pub(super) fn assigned(self, s: &mut UnitScope) {
        match self {
            Self::Plan => {
                let u = s.unit();
                s.stages.plan = Some((u.layer().role.clone(), u.fights_mirrored));
            }
            Self::Stages => s.stages.stages_match_plan = s.stages.plan.is_some(),
            _ => {}
        }
    }

    pub(super) fn copy_stage(self, s: &mut UnitScope, target: &str) -> Option<()> {
        match self {
            Self::Value(_) => return None,
            Self::Plan => {
                let u = s.unit();
                let (role, mirrored) = s.stages.plan.as_ref()?;
                return (role == &u.layer().role && *mirrored == u.fights_mirrored).then_some(());
            }
            Self::Stages => return s.stages.stages_match_plan.then_some(()),
            Self::KeepEntry => {
                return (!flag(s.memory(), "changes")? && s.memory().contains_key(target)).then_some(());
            }
            Self::InitialStage => {
                let index = usize::try_from(s.memory().get("stage_number")?.as_int().ok()?).ok()?;
                // On entry the script reads the unmerged stage. It will only
                // match the tick's merged stage when there is no inheritance.
                let value = {
                    let stages = s.memory().get("stages")?.as_array_ref().ok()?;
                    let raw = stages.get(index)?;
                    if !raw.as_map_ref().ok()?.get("like")?.is_unit() {
                        return None;
                    }
                    if s.stages.stage == Some(index) {
                        return Some(());
                    }
                    raw.clone()
                };
                s.remember(target, value);
                s.stages.stage = Some(index);
            }
            Self::InitialCourse => {
                let index = s.stages.stage?;
                if s.stages.course != Some(index) {
                    s.remember(target, s.memory().get("stage")?.clone());
                    s.stages.course = Some(index);
                }
            }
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
    if source.part == "enter" {
        return entry::reader(name, text);
    }
    if source.part != "tick" {
        return None;
    }
    if let Some(read) = progress::upper::reader(name, text) {
        return Some(Read::Value(read));
    }
    let read: Read = match name {
        "memory.glides_first" => Read::Value(glides_first),
        "memory.stage_number" => Read::Value(stage_number),
        "memory.stage" => Read::Stage,
        "memory.left_stage" => Read::LeftStage,
        "memory.course" => Read::Course,
        "memory.entry" => Read::KeepEntry,
        "memory.is_late" => Read::Value(is_late),
        "memory.way_out" => Read::Value(way_out),
        "memory.leaves_for" => Read::Value(leaves_for),
        "memory.repeats" => Read::Value(|s| {
            let m = s.memory();
            if present(m, "way_out")? && present(&*m.get("way_out")?.as_map_ref().ok()?, "times")? {
                return Some(m.get("repeats")?.as_int().ok()?.checked_add(1)?.into());
            }
            m.get("repeats").cloned()
        }),
        "memory.changes" => Read::Value(|s| {
            let m = s.memory();
            Some(
                (s.unit().layer().ticks == 0
                    || present(m, "way_out")?
                        && m.get("leaves_for")?.as_immutable_string_ref().ok()?.is_empty())
                .into(),
            )
        }),
        "memory.stage_ticks" => Read::Value(|s| {
            let m = s.memory();
            Some(Dynamic::from_int(if flag(m, "changes")? {
                1
            } else {
                m.get("stage_ticks")?.as_int().ok()?.checked_add(1)?
            }))
        }),
        "memory.stage_time" => Read::Value(|s| {
            let time = number(s, "time")?;
            Some(
                if flag(s.memory(), "changes")? {
                    time
                } else {
                    number(s, "stage_time")? + time
                }
                .into(),
            )
        }),
        "memory.attack_time" => {
            Read::Value(|s| Some((number(s, "attack_time")? + number(s, "time")?).into()))
        }
        "memory.reload" => Read::Value(|s| {
            if flag(s.memory(), "changes")? {
                return None;
            }
            Some((number(s, "reload")? - number(s, "time")?).max(0.).into())
        }),
        "memory.target_side" => Read::Value(progress::target_side),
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
                let c = s.memory().get("course")?.as_map_ref().ok()?;
                let start = c.get("start")?.as_map_ref().ok()?;
                return if flag(&start, "stays_on_carrier")? && s.unit().stands_on_carrier() {
                    Some(Dynamic::UNIT)
                } else {
                    start.get("vertical_speed").cloned()
                };
            }
            s.memory().get("start_lift").cloned()
        }),
        "memory.dashes" => Read::Value(|s| (!flag(s.memory(), "changes")?).then_some(Dynamic::FALSE)),
        "memory.shows_start" => Read::Value(|s| {
            if !flag(s.memory(), "changes")? {
                return Some(Dynamic::FALSE);
            }
            let stage = s.memory().get("stage")?.as_map_ref().ok()?;
            let start = stage.get("start")?.as_map_ref().ok()?;
            (!present(&start, "look_needs")?).then_some(Dynamic::TRUE)
        }),
        "lets_go" => Read::Value(|s| {
            if !flag(s.memory(), "changes")? {
                return Some(Dynamic::FALSE);
            }
            let stage = s.memory().get("stage")?.as_map_ref().ok()?;
            stage.get("start")?.as_map_ref().ok()?.get("lets_go").cloned()
        }),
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
        _ => Read::Value(progress::reader(name)?),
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
    let course = m.get("course")?.as_map_ref().ok()?;
    let start = course.get("start")?.as_map_ref().ok()?;
    let way = start.get("way")?.as_immutable_string_ref().ok()?;
    if !flag(m, "follows")? || way.as_str() == "range" {
        return m.get("range").cloned();
    }
    if present(&start, "leap")? {
        return None;
    }
    let name = match way.as_str() {
        "target" => "way",
        "gap" => "gap",
        _ => return None,
    };
    let past = flag(m, "begins")?
        && (flag(m, "is_late")? || flag(m, "has_waited")?)
        && s.unit().layer().ticks > 0
        && !flag(&start, "renews")?
        && !flag(&start, "driven")?;
    m.get(if past { "last_distances" } else { "distances" })?
        .as_map_ref()
        .ok()?
        .get(name)
        .cloned()
}

fn leaves_for(s: &UnitScope) -> Option<Dynamic> {
    let m = s.memory();
    if !present(m, "way_out")? {
        return Some("".into());
    }
    let exit = m.get("way_out")?.as_map_ref().ok()?;
    let over = exit.get("over")?;
    if !over.is_unit() {
        return match over.as_immutable_string_ref().ok()?.as_str() {
            "hover" | "stand" => None,
            "end" => m.get("ends_as").cloned(),
            _ => Some(over.clone()),
        };
    }
    if exit.get("to")?.as_array_ref().ok()?.is_empty()
        && m.get("stage_number")?.as_int().ok()?.checked_add(1)?
            == m.get("stages")?.as_array_ref().ok()?.len() as INT
    {
        return m.get("ends_as").cloned();
    }
    Some("".into())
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
            let glides = stage.get("glides_first")?;
            return if glides.is_unit() {
                Some((stage.get("turn_speed")?.as_immutable_string_ref().ok()?.as_str() != "aim").into())
            } else {
                Some(glides.as_bool().ok()?.into())
            };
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
    let overlay = stage.as_map_ref().ok()?;
    let like = overlay.get("like")?;
    if like.is_unit() {
        return Some(stage.clone());
    }
    // The stock action inherits from the first matching stage. Merge once
    // so the existing stage/left_stage/course cache can also serve repeats.
    let like = like.as_immutable_string_ref().ok()?;
    for base in stages.iter() {
        let base = base.as_map_ref().ok()?;
        let name = base.get("name")?;
        if name.is_unit() || name.as_immutable_string_ref().ok()?.as_str() != like.as_str() {
            continue;
        }
        let mut merged = base.clone();
        for field in [
            "sequence",
            "sequences",
            "lower",
            "legs_clip",
            "legs_go_on",
            "start",
        ] {
            merged.insert(field.into(), overlay.get(field)?.clone());
        }
        let exits = overlay.get("exits")?;
        if !exits.as_array_ref().ok()?.is_empty() {
            merged.insert("exits".into(), exits.clone());
        }
        return Some(Dynamic::from_map(merged));
    }
    Some(stage.clone())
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
            || flag(&e, "gun_aimed")? && !unit.layer().gun.is_aimed
            || flag(&e, "looped")? && !unit.layer().animation.is_looping
            || flag(&e, "repeated")? && !unit.layer().sequence.has_repeated
            || flag(&e, "blended")? && unit.layer().animation.is_blending()
            || flag(&e, "specials")? && !s.input().special_pressed
            || flag(&e, "jumps")? && !s.input().jump_asked
            || flag(&e, "moves")?
                && !s.input().moves_anew()
                && !(flag(&stage, "lets_act")? && s.input().moves)
            || flag(&e, "lifted")? && !flag(m, "was_lifted")?
            || flag(&e, "descends")? && unit.vertical_speed > -f32::EPSILON
            || flag(&e, "blind")? && flag(m, "follows")?
            || flag(&e, "behind")? && !flag(m, "is_behind")?
            || flag(&e, "blocked")? && !flag(m, "is_blocked")?
            || flag(&e, "finished")? && !flag(m, "is_over")?
            || flag(&e, "struck")? && !flag(m, "has_struck_before")?
            || flag(&e, "missed")? && unit.empty_ammunition.is_none()
        {
            continue;
        }
        if flag(&e, "aimed")? {
            let aimed = if flag(m, "shoots")? || flag(&e, "moves_at_once")? || flag(&e, "is_seen_at_once")? {
                flag(m, "is_aimed")?
            } else {
                flag(m, "was_aimed")? && (unit.layer().ticks > 1 || flag(&stage, "aims_at_once")?)
            };
            if !aimed {
                continue;
            }
        }
        if let Ok(name) = e.get("lacks")?.as_immutable_string_ref()
            && unit.ammunition.get(name.as_str())?.count > 0
        {
            continue;
        }
        if let Ok(name) = e.get("has")?.as_immutable_string_ref()
            && (unit.ammunition.get(name.as_str())?.count == 0
                || name.as_str() == "shot" && m.get("shots_left")?.as_int() == Ok(0))
        {
            continue;
        }
        if let Ok(signal) = e.get("signal")?.as_int()
            && !unit.layer().sequence.signals.contains(&signal)
        {
            continue;
        }
        let stances = e.get("stances")?.as_array_ref().ok()?;
        if !stances.is_empty() {
            let legs = m.get("legs")?.as_immutable_string_ref().ok()?;
            let action = m.get("legs_action")?.as_immutable_string_ref().ok()?;
            if !stances.iter().any(|v| {
                v.as_immutable_string_ref()
                    .is_ok_and(|name| name.as_str() == legs.as_str() || name.as_str() == action.as_str())
            }) {
                continue;
            }
        }
        let times = e.get("times")?;
        if let Ok(name) = times.as_immutable_string_ref() {
            let borg = s.borg_value()?.read_lock::<Map>()?;
            let extra = borg.get("extra")?.as_map_ref().ok()?;
            if m.get("repeats")?.as_int().ok()? >= extra.get(name.as_str())?.as_int().ok()? {
                continue;
            }
        } else if let Ok(limit) = times.as_float() {
            let repeats = m.get("repeats")?.as_int().ok()?;
            if (0..=16_777_216).contains(&repeats) && repeats as f32 >= limit {
                continue;
            }
        }
        if let Ok(ticks) = e.get("finished_ticks")?.as_float()
            && (!flag(m, "is_over")?
                || difference(ticks + number(s, "extra_ticks")?, number(s, "finished_ticks")?) > f32::EPSILON)
        {
            continue;
        }
        // A dragon's breath counts the entire attack across stages. Button
        // presses can extend it right up to the tick when it would end.
        if let Ok(ticks) = e.get("attack_ticks")?.as_float()
            && difference(ticks + number(s, "extra_ticks")?, number(s, "attack_time")?) > f32::EPSILON
        {
            continue;
        }
        // A flying strike can spend many ticks outside its closing range.
        // Keep named limits and uncertain comparisons in the script.
        if present(&e, "gap")? || present(&e, "reach")? {
            if !flag(m, "follows")? || flag(m, "is_waiting")? {
                continue;
            }
            if !unit.was_touching_target {
                let way = unit.way_from_start();
                if let Ok(gap) = e.get("gap")?.as_float()
                    && difference(way.length() / unit.size, gap) > f32::EPSILON
                {
                    continue;
                }
                if let Ok(reach) = e.get("reach")?.as_float()
                    && difference(way.xz().length() / unit.size, reach) > f32::EPSILON
                {
                    continue;
                }
            }
        }
        // A held beam waits for its minimum duration and the animation
        // mark. Stock upper-body shots use a named delay between shots.
        // Only reject the exit while its minimum time has not elapsed.
        if present(&e, "ticks")? {
            let value = e.get("ticks")?;
            let ticks = if let Ok(ticks) = value.as_float() {
                ticks
            } else {
                let name = value.as_immutable_string_ref().ok()?;
                let borg = s.borg_value()?.read_lock::<Map>()?;
                let extra = borg.get("extra")?.as_map_ref().ok()?;
                let delay = extra.get(name.as_str())?.as_int().ok()?;
                if !(0..=16_777_216).contains(&delay) {
                    return None;
                }
                delay as f32
            };
            if difference(number(s, "extra_ticks")? + ticks, number(s, "stage_time")?) > f32::EPSILON {
                continue;
            }
        }
        if let Ok(ticks) = e.get("unaimed_ticks")?.as_float()
            && difference(ticks, number(s, "unaimed_ticks")?) > f32::EPSILON
        {
            continue;
        }
        if !flag(&e, "before_clip")? && wrong_sign(m, &e)? {
            continue;
        }
        return None;
    }
    Some(Dynamic::UNIT)
}

fn wrong_sign(m: &Map, exit: &Map) -> Option<bool> {
    for key in ["mark", "link", "body_mark"] {
        let value = exit.get(key)?;
        if value.is_unit() {
            continue;
        }
        let signs = m.get("signs")?.as_map_ref().ok()?;
        if let Ok(mark) = value.as_int() {
            // The script checks only the keys present in the current signs.
            signs.get(key)?;
            let numbers = m.get("numbers")?.as_map_ref().ok()?;
            if numbers.get(key)?.as_int().ok()? != mark {
                return Some(true);
            }
            continue;
        }
        let actual = signs.get(key)?.as_immutable_string_ref().ok()?;
        let wanted = value.as_immutable_string_ref().ok()?;
        if actual.as_str() != wanted.as_str() && (wanted.as_str() != "any" || actual.as_str() == "none") {
            return Some(true);
        }
    }
    Some(false)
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
    fn contact_and_block_counters_match_the_stock_parser() {
        let plan: Plan = toml::from_str(include_str!(
            "../../../../content/definitions/actions/planned_strike.toml"
        ))
        .unwrap();
        let key = capsule_content::layer::DefinitionKey {
            kind: DefinitionKind::Action,
            id: "planned_strike".parse().unwrap(),
        };
        let source = AssignmentSource {
            definition: &key,
            part: "tick",
            subject: crate::script::AssignmentSubject::Unit,
        };
        let engine = ScriptEngine::new();
        let mut s = UnitScope::new(&engine, UnitState::default(), Dynamic::UNIT, Dynamic::UNIT);
        for field in ["blocked_ticks", "touched_ticks"] {
            let name = format!("memory.{field}");
            let (_, text) = plan.tick.0.iter().find(|(k, _)| k == &name).unwrap();
            let script = engine
                .expression(text, source.place(&name), source.subject)
                .unwrap();
            let Some(Read::Value(read)) = reader(&source, &name, text) else {
                panic!("missing {field}");
            };
            for changes in [false, true] {
                for active in [false, true] {
                    s.remember(field, Dynamic::from_int(7));
                    s.remember("changes", changes.into());
                    s.remember("is_blocked", active.into());
                    s.unit_mut().has_just_touched_afar = active;
                    let expected = script.evaluate(&engine, &mut s).unwrap().as_int().unwrap();
                    assert_eq!(
                        read(&s).unwrap().as_int(),
                        Ok(expected),
                        "{field} changes={changes} active={active}"
                    );
                }
            }
        }
    }

    #[test]
    fn shot_readers_only_replace_matching_stock_expressions() {
        let key = capsule_content::layer::DefinitionKey {
            kind: DefinitionKind::Action,
            id: "planned_shot".parse().unwrap(),
        };
        let source = AssignmentSource {
            definition: &key,
            part: "tick",
            subject: crate::script::AssignmentSubject::Unit,
        };
        let text = "if memory.begins { 1 } else { memory.course_ticks + 1 }";
        let Some(Read::Value(read)) = reader(&source, "memory.course_ticks", text) else {
            panic!("missing stock counter");
        };
        assert!(reader(&source, "memory.course_ticks", "memory.course_ticks + 2").is_none());
        let engine = ScriptEngine::new();
        let mut s = UnitScope::new(&engine, UnitState::default(), Dynamic::UNIT, Dynamic::UNIT);
        assert!(read(&s).is_none());
        s.remember("begins", Dynamic::TRUE);
        assert_eq!(read(&s).unwrap().as_int(), Ok(1));
        s.remember("begins", Dynamic::FALSE);
        s.remember("course_ticks", Dynamic::from_int(15));
        assert_eq!(read(&s).unwrap().as_int(), Ok(16));
        s.remember("course_ticks", Dynamic::from_int(INT::MAX));
        assert!(read(&s).is_none());
    }

    #[test]
    fn upper_shot_reads_the_live_legs_only_for_the_stock_expression() {
        let upper: Plan = toml::from_str(include_str!(
            "../../../../content/definitions/actions/planned_upper_shot.toml"
        ))
        .unwrap();
        let (_, text) = upper.tick.0.iter().find(|(key, _)| key == "memory.legs").unwrap();
        let read = progress::upper::reader("memory.legs", text).unwrap();
        assert!(progress::upper::reader("memory.legs", "unit.stance").is_none());
        let engine = ScriptEngine::new();
        let mut s = UnitScope::new(&engine, UnitState::default(), Dynamic::UNIT, Dynamic::UNIT);
        s.unit_mut().body.action = "dash_rest".into();
        let legs = |s: &UnitScope| read(s).unwrap().into_string().unwrap();
        assert_eq!(legs(&s), "stepping");
        s.unit_mut().body.sequence.is_finished = true;
        assert_eq!(legs(&s), "standing");
        s.unit_mut().body.stance = "jumping".into();
        assert_eq!(legs(&s), "airborne");
    }

    #[test]
    fn a_number_requires_the_exact_mark_even_when_the_sign_matches() {
        let mut memory = Map::from([
            (
                "signs".into(),
                Map::from([("mark".into(), "positive".into())]).into(),
            ),
            (
                "numbers".into(),
                Map::from([("mark".into(), 2_i64.into())]).into(),
            ),
        ]);
        let mut exit = Map::from([
            ("mark".into(), 1_i64.into()),
            ("link".into(), Dynamic::UNIT),
            ("body_mark".into(), Dynamic::UNIT),
        ]);
        assert_eq!(wrong_sign(&memory, &exit), Some(true));
        exit.insert("mark".into(), 2_i64.into());
        assert_eq!(wrong_sign(&memory, &exit), Some(false));
        memory.remove("numbers");
        assert_eq!(wrong_sign(&memory, &exit), None);
    }

    #[test]
    fn only_reject_an_attack_stage_when_every_exit_is_closed() {
        use capsule_content::definition::borg::attack::{MarkSign, PlanNumber, StageExit};
        use capsule_content::definition::borg::combat::{AmmunitionDefinition, Reload};
        let engine = ScriptEngine::new();
        let extra = Map::from([
            ("delay".into(), Dynamic::from_int(16)),
            ("limit".into(), Dynamic::from_int(2)),
        ]);
        let borg = Map::from([("extra".into(), Dynamic::from_map(extra))]);
        let mut s = UnitScope::new(&engine, UnitState::default(), borg.into(), Dynamic::UNIT);
        s.unit_mut().body.ticks = 4;
        s.unit_mut().ammunition.insert(
            "shot".into(),
            crate::unit::AmmunitionState::new(AmmunitionDefinition {
                initial: 1,
                maximum: 1,
                reload: Reload::Never,
                reload_ticks: 0,
            }),
        );
        s.remember("shots_left", Dynamic::UNIT);
        s.remember("legs", "standing".into());
        s.remember("legs_action", "idle".into());
        s.remember(
            "signs",
            Map::from([("body_mark".into(), Dynamic::from("negative"))]).into(),
        );
        s.remember("stage_time", 15_f32.into());
        s.remember("extra_ticks", 0_f32.into());
        s.remember("repeats", 1_i64.into());
        let blocked = |s: &mut UnitScope, list: &[StageExit]| {
            let exits = rhai::serde::to_dynamic(list).unwrap();
            s.remember("stage", Map::from([("exits".into(), exits)]).into());
            way_out(s).is_some_and(|v| v.is_unit())
        };
        let mut exit = StageExit {
            ticks: Some(PlanNumber::Named("delay".into())),
            times: Some(PlanNumber::Named("limit".into())),
            stances: vec!["idle".into()],
            has: Some("shot".into()),
            ..Default::default()
        };
        let mut other = StageExit {
            body_mark: Some(MarkSign::Positive),
            ..Default::default()
        };
        assert!(blocked(&mut s, &[exit.clone(), other.clone()]));
        s.remember("stage_time", 16_f32.into());
        assert!(!blocked(&mut s, &[other.clone(), exit.clone()]));
        s.remember("repeats", 2_i64.into());
        assert!(blocked(&mut s, &[exit.clone(), other.clone()]));
        other.before_clip = true;
        assert!(!blocked(&mut s, &[exit.clone(), other]));
        s.remember("repeats", 0_i64.into());
        s.remember("shots_left", 0_i64.into());
        assert!(blocked(&mut s, &[exit.clone()]));
        s.remember("shots_left", 1_i64.into());
        exit.stances = vec!["running".into()];
        assert!(blocked(&mut s, &[exit.clone()]));
        exit.stances.clear();
        exit.ticks = Some(PlanNumber::Named("unknown".into()));
        assert!(!blocked(&mut s, &[exit]));

        let long = StageExit {
            attack_ticks: Some(180.),
            ..Default::default()
        };
        s.remember("extra_ticks", 3_f32.into());
        s.remember("attack_time", 182_f32.into());
        assert!(blocked(&mut s, std::slice::from_ref(&long)));
        s.remember("attack_time", 183_f32.into());
        assert!(!blocked(&mut s, &[long]));
        let repeat = StageExit {
            times: Some(PlanNumber::Exactly(4.)),
            ..Default::default()
        };
        s.remember("repeats", 3_i64.into());
        assert!(!blocked(&mut s, std::slice::from_ref(&repeat)));
        s.remember("repeats", 4_i64.into());
        assert!(blocked(&mut s, &[repeat]));
    }

    #[test]
    fn presses_extend_attacks_by_button_or_by_press_number() {
        use capsule_content::definition::borg::attack::AttackStage;
        let engine = ScriptEngine::new();
        let mut s = UnitScope::new(&engine, UnitState::default(), Dynamic::UNIT, Dynamic::UNIT);
        let read = |s: &UnitScope, key| progress::reader(key).unwrap()(s).unwrap();
        s.input_mut().presses = 3;
        s.input_mut().special_pressed = true;
        s.remember("changes", true.into());
        s.remember("had_gained", 3_f32.into());
        s.remember("had_presses", 4_i64.into());
        for (table, count, resets, total) in [
            ("gains=[2], most=8, goes_on=true", 3, false, 8.),
            ("gains=[5,2,1], most=8", 3, true, 4.),
            ("gains=[2], most=8, button='special'", 1, true, 5.),
            ("gains=[2], most=8, button='attack'", 0, true, 3.),
        ] {
            let stage: AttackStage = toml::from_str(&format!("mash = {{ {table} }}")).unwrap();
            s.remember("stage", rhai::serde::to_dynamic(stage).unwrap());
            let presses = read(&s, "memory.new_presses");
            assert_eq!(presses.as_int(), Ok(count));
            assert_eq!(read(&s, "memory.is_new_count").as_bool(), Ok(resets));
            s.remember("new_presses", presses);
            s.remember("most_gained", read(&s, "memory.most_gained"));
            s.remember("gained", read(&s, "memory.gained"));
            assert_eq!(read(&s, "memory.extra_ticks").as_float(), Ok(total));
            assert_eq!(read(&s, "memory.has_gained_all").as_bool(), Ok(total == 8.));
        }
    }

    #[test]
    fn repeated_stages_keep_inherited_exits_unless_they_supply_their_own() {
        let engine = ScriptEngine::new();
        let mut scope = UnitScope::new(&engine, UnitState::default(), Dynamic::UNIT, Dynamic::UNIT);
        let base = Map::from([
            ("name".into(), "first".into()),
            ("glide".into(), Dynamic::from_float(3.)),
            ("sequence".into(), "original".into()),
            ("exits".into(), Dynamic::from_array(vec!["inherited".into()])),
        ]);
        for (exits, expected) in [(vec![], "inherited"), (vec!["own".into()], "own")] {
            let overlay = Map::from([
                ("like".into(), "first".into()),
                ("sequence".into(), "repeat".into()),
                ("sequences".into(), Dynamic::UNIT),
                ("lower".into(), Dynamic::UNIT),
                ("legs_clip".into(), Dynamic::UNIT),
                ("legs_go_on".into(), Dynamic::FALSE),
                ("start".into(), Dynamic::UNIT),
                ("exits".into(), Dynamic::from_array(exits)),
            ]);
            scope.remember(
                "stages",
                Dynamic::from_array(vec![base.clone().into(), overlay.into()]),
            );
            scope.remember("stage_number", Dynamic::from_int(1));
            Read::Stage.copy_stage(&mut scope, "stage").unwrap();
            // Re-entering reads the raw overlay before the first tick merges it.
            assert!(Read::InitialStage.copy_stage(&mut scope, "stage").is_none());
            let merged = scope.memory()["stage"].as_map_ref().unwrap();
            assert_eq!(merged["glide"].as_float(), Ok(3.));
            assert_eq!(merged["sequence"].clone().into_string().unwrap(), "repeat");
            let exits = merged["exits"].as_array_ref().unwrap();
            assert_eq!(exits[0].clone().into_string().unwrap(), expected);
        }
    }

    #[test]
    fn closing_range_preserves_contact_and_near_equality() {
        use crate::unit::{Struck, Target, UnitId};
        use capsule_content::definition::borg::attack::{PlanNumber, StageExit};
        use glam::Vec3;
        let engine = ScriptEngine::new();
        let mut s = UnitScope::new(&engine, UnitState::default(), Dynamic::UNIT, Dynamic::UNIT);
        s.unit_mut().body.ticks = 4;
        s.unit_mut().size = 2.;
        s.unit_mut().target = Some(Target {
            what: Struck::Unit(UnitId::new(1)),
            unit: UnitId::new(1),
            point: Vec3::new(6., 8., 0.),
            origin: Vec3::ZERO,
            feet: Vec3::X * 6.,
            height: 8.,
            is_ally: false,
        });
        s.remember("follows", Dynamic::TRUE);
        s.remember("is_waiting", Dynamic::FALSE);
        let blocked = |s: &mut UnitScope, gap: Option<PlanNumber>, reach: Option<PlanNumber>| {
            let exit = StageExit {
                gap,
                reach,
                ..Default::default()
            };
            let exits = rhai::serde::to_dynamic([exit]).unwrap();
            s.remember("stage", Map::from([("exits".into(), exits)]).into());
            way_out(s).is_some_and(|v| v.is_unit())
        };
        let limit = |n| Some(PlanNumber::Exactly(n));
        assert!(!blocked(&mut s, limit(5.), limit(3.)));
        assert!(!blocked(&mut s, limit(5_f32.next_down()), None));
        assert!(blocked(&mut s, limit(4.9), None));
        assert!(blocked(&mut s, None, limit(2.9)));
        assert!(!blocked(&mut s, Some(PlanNumber::Named("named".into())), None));
        s.unit_mut().was_touching_target = true;
        assert!(!blocked(&mut s, limit(1.), limit(1.)));
        s.remember("is_waiting", Dynamic::TRUE);
        assert!(blocked(&mut s, limit(1.), None));
        s.remember("is_waiting", Dynamic::FALSE);
        s.remember("follows", Dynamic::FALSE);
        assert!(blocked(&mut s, None, limit(20.)));
    }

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
