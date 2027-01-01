//! A shot can occupy the upper layer while the body keeps walking or
//! finishes a dash. Use the same live layer and field writers as the script.
use super::*;
use crate::script::planned::{Plan, motion};
use std::sync::LazyLock;

pub(in crate::script::planned) fn reader(key: &str, text: &str) -> Option<Evaluate> {
    static UPPER: LazyLock<Option<Plan>> = LazyLock::new(|| {
        toml::from_str(include_str!(
            "../../../../../../content/definitions/actions/planned_upper_shot.toml"
        ))
        .ok()
    });
    let read: Evaluate = match key {
        "memory.legs" => |s| {
            let body = &s.unit().body;
            Some(if body.stance == "jumping" {
                "airborne".into()
            } else if stepped(s) {
                "standing".into()
            } else if body.action == "dash_rest" {
                "stepping".into()
            } else {
                body.stance.clone().into()
            })
        },
        "memory.legs_action" => |s| {
            let action = &s.unit().body.action;
            Some(if stepped(s) {
                "idle".into()
            } else if action == "dash_rest" {
                "dash_end".into()
            } else {
                action.clone().into()
            })
        },
        "memory.legs_clip" => |s| s.memory().get("last_clip").cloned(),
        "memory.ends_late" | "memory.dashes" | "memory.slides" => |_| Some(Dynamic::FALSE),
        "memory.is_aimed" => aimed,
        "torso_turn" => |s| {
            let m = s.memory();
            let stage = m.get("stage")?.as_map_ref().ok()?;
            if flag(m, "is_behind")?
                || equals(&stage, "turns", "never")?
                || present(m, "way_out")? && flag(&*m.get("way_out")?.as_map_ref().ok()?, "pressed")?
            {
                return Some(s.unit().torso_turn.into());
            }
            Some(motion::approach(
                s.unit().torso_turn,
                turn(s)?.clamp(-90., 90.),
                11.25,
            ))
        },
        "memory.stage_time" => |s| {
            let m = s.memory();
            if flag(m, "changes")? {
                return m.get("time").cloned();
            }
            if flag(m, "is_behind")?
                && equals(m, "legs", "airborne")?
                && equals(&*m.get("stage")?.as_map_ref().ok()?, "legs_turn", "behind_in_air")?
            {
                return m.get("stage_time").cloned();
            }
            Some((number(s, "stage_time")? + number(s, "time")?).into())
        },
        "gun" => |s| {
            let stage = s.memory().get("stage")?.as_map_ref().ok()?;
            if flag(&stage, "rests_gun")? {
                return Some("".into());
            }
            if !present(&stage, "gun")? {
                return s.memory().get("gun").cloned();
            }
            if flag(&stage, "is_gun_signalled")? && !s.unit().layer().sequence.aims {
                return Some("".into());
            }
            stage.get("gun").cloned()
        },
        "memory.legs_turn" => |s| {
            let m = s.memory();
            let turning = field(s, "stage", "legs_turn")?;
            let name = turning.as_immutable_string_ref().ok()?;
            if flag(m, "follows")?
                && (name.as_str() == "always"
                    || name.as_str() == "behind_in_air"
                        && flag(m, "is_behind")?
                        && equals(m, "legs", "airborne")?)
            {
                return Some(name.clone().into());
            }
            Some("never".into())
        },
        "facing" => |s| {
            let facing = s.unit().facing.degrees();
            if equals(s.memory(), "legs_turn", "never")? {
                return Some(facing.into());
            }
            let target = heading(s) + field(s, "stage", "turned_by")?.as_float().ok()?;
            Some(motion::approach(facing, target, number(s, "turn_rate")?))
        },
        "memory.pushes" => |s| {
            let m = s.memory();
            if !flag(m, "changes")? || !equals(m, "legs", "airborne")? {
                return Some(Dynamic::FALSE);
            }
            let stage = m.get("stage")?.as_map_ref().ok()?;
            Some(present(&*stage.get("start")?.as_map_ref().ok()?, "speed")?.into())
        },
        "heading" => |s| {
            let m = s.memory();
            if equals(m, "legs_turn", "behind_in_air")? {
                return Some(s.unit().facing.degrees().into());
            }
            if flag(m, "pushes")? {
                return None;
            }
            Some(s.unit().heading.degrees().into())
        },
        "memory.stays" => |s| Some(s.unit().stays_put.into()),
        "covers_legs" => |s| {
            Some(
                (field(s, "plan", "covers_legs")?.as_bool().ok()?
                    && s.unit().body.stance == "standing"
                    && (flag(s.memory(), "is_new")? || s.unit().layer().covers_legs))
                    .into(),
            )
        },
        "speed" => |s| (!flag(s.memory(), "pushes")?).then(|| s.unit().speed.into()),
        "vertical_speed" => |s| (!flag(s.memory(), "pushes")?).then(|| s.unit().vertical_speed.into()),
        "gravity" => |s| (!flag(s.memory(), "pushes")?).then(|| s.unit().gravity.into()),
        "acceleration" => |s| (!flag(s.memory(), "pushes")?).then(|| s.unit().acceleration.into()),
        _ => return None,
    };
    UPPER
        .as_ref()?
        .tick
        .0
        .iter()
        .any(|(k, v)| k == key && v == text)
        .then_some(read)
}

fn stepped(s: &UnitScope) -> bool {
    let body = &s.unit().body;
    body.sequence.is_finished && matches!(body.action.as_str(), "dash_end" | "dash_rest")
}

fn turn(s: &UnitScope) -> Option<f32> {
    Some(if flag(s.memory(), "follows")? {
        Heading::from_degrees(s.unit().facing.degrees()).turn_to(Heading::from_degrees(heading(s)))
    } else {
        0.
    })
}

fn aimed(s: &UnitScope) -> Option<Dynamic> {
    let m = s.memory();
    let turn = turn(s)?;
    let stage = m.get("stage")?.as_map_ref().ok()?;
    let within = |angle: f32, limit: f32| difference(angle.abs(), limit) < f32::EPSILON;
    Some(
        if !equals(m, "gun", "")? {
            (flag(m, "is_all_around")? || within(turn, 101.25))
                && (flag(&stage, "rests_gun")? || s.unit().layer().gun.is_aimed)
        } else if flag(m, "has_guns")? {
            false
        } else if equals(&stage, "turns", "never")? {
            within(turn, 11.25)
        } else {
            within(turn, 101.25) && within(s.unit().torso_turn - turn.clamp(-90., 90.), 11.25)
        }
        .into(),
    )
}
