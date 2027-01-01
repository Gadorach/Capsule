//! Movement decisions for the common case of an attack continuing along
//! its current course. Special impulses still use the full script.
use super::*;

pub(super) fn reader(name: &str) -> Option<Evaluate> {
    Some(match name {
        "memory.homing_gap" => |s| {
            absent(s, "stage", "climbs")?;
            let u = s.unit();
            let rise = u.way_from_aim().y + 0.0;
            let way = u.way_from_start().xz().length() / u.size;
            Some(libm::sqrtf(way * way + rise * rise).into())
        },
        "memory.sees" => |s| {
            let stage = s.memory().get("stage")?.as_map_ref().ok()?;
            if flag(s.memory(), "changes")? && flag(&*stage.get("start")?.as_map_ref().ok()?, "loses_target")?
            {
                return Some(Dynamic::FALSE);
            }
            if flag(&stage, "loses_touched")?
                || scalar(&stage, "loses_within")? > 0.
                || scalar(&stage, "loses_gap")? > 0.
            {
                return None;
            }
            Some(
                (flag(s.memory(), "sees")? && !(flag(&stage, "loses_when_landed")? && s.unit().grounded))
                    .into(),
            )
        },
        "memory.has_waited" => |s| s.memory().get("is_waiting").cloned(),
        "memory.has_waited_anew" => |s| s.memory().get("waits_anew").cloned(),
        "memory.begins" => |s| {
            let m = s.memory();
            Some((flag(m, "has_waited")? || flag(m, "changes")? && !flag(m, "is_waiting")?).into())
        },
        "memory.course_ticks" => |s| elapsed(s, "course_ticks", "begins", true),
        "memory.ends_late" => |s| {
            let m = s.memory();
            Some((flag(m, "is_late")? && present(m, "way_out")? && !equals(m, "leaves_for", "")?).into())
        },
        "ends_at_once" => |s| s.memory().get("ends_late").cloned(),
        "memory.stays" => |s| {
            if flag(s.memory(), "is_waiting")? {
                return None;
            }
            s.memory().get("ends_late").cloned()
        },
        "stays_put" => |s| s.memory().get("stays").cloned(),
        "memory.is_fresh" => {
            |s| Some((flag(s.memory(), "is_new")? && !flag(s.memory(), "is_waiting")?).into())
        }
        "memory.waits_anew" => {
            |s| Some((flag(s.memory(), "is_new")? && flag(s.memory(), "is_waiting")?).into())
        }
        "memory.is_turn" => |s| {
            let period = field(s, "course", "turn_ticks")?.as_int().ok()?;
            Some(
                (integer(s.memory(), "course_ticks")?
                    .checked_sub(1)?
                    .checked_rem(period)?
                    == 0)
                    .into(),
            )
        },
        "memory.settling" => |s| {
            absent(s, "course", "settles")?;
            Some(Dynamic::UNIT)
        },
        "memory.legs_turn" => |_| Some("never".into()),
        "memory.faced" => |s| Some(s.unit().facing.degrees().into()),
        "memory.is_turning" => |s| {
            let m = s.memory();
            let c = m.get("course")?.as_map_ref().ok()?;
            if integer(m, "course_ticks")? <= integer(&c, "first_turn")? {
                return Some(Dynamic::FALSE);
            }
            let turns = c.get("turns")?.as_immutable_string_ref().ok()?;
            Some(
                match turns.as_str() {
                    "always" => true,
                    "aims" => s.unit().layer().sequence.aims && !flag(m, "is_freed")?,
                    "held" => s.input().attack,
                    "behind" => flag(m, "is_behind")?,
                    "beyond_torso" => flag(m, "is_beyond_torso")?,
                    _ => false,
                }
                .into(),
            )
        },
        "whirl_turn" => |s| (!present(s.memory(), "settling")?).then_some(Dynamic::UNIT),
        "memory.drifting" => |s| {
            absent(s, "course", "drifts")?;
            Some("waits".into())
        },
        "memory.drift" => |s| {
            absent(s, "course", "drifts")?;
            s.memory().get("drift").cloned()
        },
        "memory.thrown" => |s| {
            absent(s, "course", "bounces")?;
            Some(Dynamic::UNIT)
        },
        "memory.thrown_tempo" => |s| Some(s.unit().tempo.into()),
        "memory.homing_from" => |s| {
            Some(
                if flag(s.memory(), "homes")? {
                    s.unit().heading
                } else {
                    s.unit().facing
                }
                .degrees()
                .into(),
            )
        },
        "heading" => direction,
        "memory.homes" => |s| {
            Some(
                (field(s, "course", "heading")?
                    .as_immutable_string_ref()
                    .ok()?
                    .as_str()
                    == "homing")
                    .into(),
            )
        },
        "memory.is_in_air" => in_air,
        "flies" => |s| s.memory().get("is_in_air").cloned(),
        "memory.was_kept_down" => {
            |s| Some((flag(s.memory(), "keeps_ground")? && number(s, "next_climb")? > f32::EPSILON).into())
        }
        "memory.keeps_ground" => |s| {
            Some(
                (field(s, "course", "keeps_ground")?.as_bool().ok()? && !flag(s.memory(), "is_in_air")?)
                    .into(),
            )
        },
        "keeps_ground" => |s| s.memory().get("keeps_ground").cloned(),
        "clip_goes_ahead" => |s| {
            Some(
                (field(s, "course", "heading")?
                    .as_immutable_string_ref()
                    .ok()?
                    .as_str()
                    == "backwards")
                    .into(),
            )
        },
        "glide" => |s| {
            absent(s, "course", "glide_slows")?;
            Some(field(s, "course", "glide")?.as_float().ok()?.into())
        },
        "memory.seek_share" => |s| {
            absent(s, "course", "seeks")?;
            Some(0.0_f32.into())
        },
        "memory.last_distances" => |s| s.memory().get("distances").cloned(),
        "memory.distances" => |s| {
            let u = s.unit();
            let left = u.aim_point - u.hips;
            let way = u.way_from_start();
            Some(Dynamic::from_map(Map::from([
                ("way".into(), (way.xz().length() / u.size).into()),
                ("gap".into(), (way.length() / u.size).into()),
                (
                    "leap".into(),
                    (libm::sqrtf(left.x * left.x + left.z * left.z) / u.size).into(),
                ),
            ])))
        },
        "memory.highest_flight" => |s| {
            let course = s.memory().get("course")?.as_map_ref().ok()?;
            if !present(&course, "flight")? {
                return Some(0_f32.into());
            }
            let flight = course.get("flight")?.as_map_ref().ok()?;
            Some(
                if present(&flight, "speed")? {
                    scalar(&flight, "speed")?
                } else {
                    0.
                }
                .into(),
            )
        },
        "memory.flight_speed" => |s| {
            let m = s.memory();
            let course = m.get("course")?.as_map_ref().ok()?;
            if !present(&course, "flight")? {
                return Some(0_f32.into());
            }
            let flight = course.get("flight")?.as_map_ref().ok()?;
            if flag(m, "stays")? || present(&flight, "way_ticks")? && !flag(m, "begins")? {
                return Some(number(s, "flight_speed")?.into());
            }
            None
        },
        "memory.turn_rate" => |s| {
            let course = s.memory().get("course")?.as_map_ref().ok()?;
            let borg = s.borg_value()?.read_lock::<Map>()?;
            let aim = borg.get("aim")?.as_map_ref().ok()?;
            let rate = match course.get("turn_speed")?.as_immutable_string_ref().ok()?.as_str() {
                "aim" => scalar(&aim, "turn_rate")?,
                "at_once" => 360.,
                _ => scalar(&aim, "strike_turn_rate")?,
            };
            Some((rate * scalar(&course, "turn_share")? * number(s, "time")?).into())
        },
        "tilt" => |s| {
            if present(s.memory(), "way_out")? {
                return None;
            }
            Some(
                if field(s, "course", "tilts")?.as_bool().ok()? {
                    number(s, "pitch")?
                } else {
                    s.unit().tilt * 0.5
                }
                .into(),
            )
        },
        "memory.speed_share" => |s| {
            if flag(s.memory(), "begins")? {
                let c = s.memory().get("course")?.as_map_ref().ok()?;
                let start = c.get("start")?.as_map_ref().ok()?;
                if present(&start, "speed_share")? {
                    return Some(scalar(&start, "speed_share")?.into());
                }
            }
            Some(1.0_f32.into())
        },
        "memory.thrust" => |s| no_impulse(s, "thrust"),
        "memory.leap_speed" => |s| no_impulse(s, "leap"),
        "memory.thrust_pitch" => |s| {
            let c = s.memory().get("course")?.as_map_ref().ok()?;
            if !c.get("start")?.as_map_ref().ok()?.get("dive")?.is_unit() {
                return None;
            }
            s.memory().get("pitch").cloned()
        },
        "memory.resumes_drive" => |s| {
            let layer = s.unit().layer();
            (!layer.plays_at_once || layer.held_drive.is_none() || flag(s.memory(), "is_new")?)
                .then_some(Dynamic::FALSE)
        },
        "memory.given_drive" => |s| {
            let m = s.memory();
            if flag(m, "has_taken_drive")? {
                return Some(0.0_f32.into());
            }
            if flag(m, "resumes_drive")? || flag(m, "takes_drive")? {
                return None;
            }
            let c = m.get("course")?.as_map_ref().ok()?;
            let start = c.get("start")?.as_map_ref().ok()?;
            Some(
                if flag(&start, "drives_late")? && !flag(m, "had_drive")? {
                    0.
                } else {
                    s.unit().layer().sequence.drive
                }
                .into(),
            )
        },
        "memory.had_drive" => |s| Some((s.unit().layer().sequence.drive.abs() > f32::EPSILON).into()),
        "memory.has_taken_drive" => {
            |s| Some((flag(s.memory(), "takes_drive")? || flag(s.memory(), "resumes_drive")?).into())
        }
        "memory.sets_off" => |s| {
            let m = s.memory();
            let c = m.get("course")?.as_map_ref().ok()?;
            let start = c.get("start")?.as_map_ref().ok()?;
            Some(
                if flag(&start, "driven")? {
                    number(s, "given_drive")? > f32::EPSILON
                        && (!flag(m, "is_fresh")? || flag(m, "takes_drive")?)
                        && !(flag(&start, "after_blending")? && s.unit().layer().animation.is_blending())
                } else {
                    flag(m, "begins")? || flag(&start, "renews")? && flag(m, "follows")?
                }
                .into(),
            )
        },
        "memory.is_driven" => {
            |s| Some((!flag(s.memory(), "is_fresh")? && number(s, "given_drive")? > f32::EPSILON).into())
        }
        "memory.is_on_ground" => |s| {
            let m = s.memory();
            Some(
                (s.unit().grounded
                    && !flag(m, "was_kept_down")?
                    && !(flag(m, "begins")?
                        && present(m, "start_lift")?
                        && number(s, "start_lift")? > f32::EPSILON))
                    .into(),
            )
        },
        "memory.slowing" => |s| {
            Some(
                if field(s, "course", "slows_each_tick")?.as_bool().ok()? {
                    1.
                } else {
                    number(s, "time")?
                }
                .into(),
            )
        },
        "memory.damping" => |s| damping(s, "damping"),
        "memory.ground_damping" => |s| {
            if flag(s.memory(), "is_on_ground")? {
                damping(s, "ground_damping")
            } else {
                Some(1.0_f32.into())
            }
        },
        "memory.near_share" => |s| {
            let c = s.memory().get("course")?.as_map_ref().ok()?;
            let u = s.unit();
            let way = u.way_from_start();
            if flag(s.memory(), "follows")?
                && (difference(scalar(&c, "near_reach")?, way.xz().length() / u.size) > f32::EPSILON
                    || difference(scalar(&c, "near_gap")?, way.length() / u.size) > f32::EPSILON)
            {
                damping(s, "near_damping")
            } else {
                Some(1.0_f32.into())
            }
        },
        "memory.last_sway" => |s| s.memory().get("sway").cloned(),
        "memory.sway_ticks" => |s| {
            absent(s, "course", "sways")?;
            Some(Dynamic::from_int(0))
        },
        "memory.sway" => |s| {
            absent(s, "course", "sways")?;
            Some(0.0_f32.into())
        },
        "memory.is_close" => |s| {
            if !flag(s.memory(), "follows")? {
                return Some(Dynamic::FALSE);
            }
            let c = s.memory().get("course")?.as_map_ref().ok()?;
            let u = s.unit();
            let way = u.way_from_start();
            Some(
                (difference(way.length() / u.size, scalar(&c, "stands_gap")?) < f32::EPSILON
                    || difference(way.xz().length() / u.size, scalar(&c, "stands_within")?) < -f32::EPSILON)
                    .into(),
            )
        },
        "memory.is_flying" => |s| {
            let course = s.memory().get("course")?.as_map_ref().ok()?;
            if !present(&course, "flight")? {
                return Some(Dynamic::FALSE);
            }
            let flight = course.get("flight")?.as_map_ref().ok()?;
            Some(
                (s.unit().layer().sequence.aims && !flag(s.memory(), "is_fresh")?
                    || !flag(&flight, "while_aiming")?)
                .into(),
            )
        },
        "memory.flight_way" => |s| {
            let course = s.memory().get("course")?.as_map_ref().ok()?;
            if present(&course, "flight")? && present(&*course.get("flight")?.as_map_ref().ok()?, "steers")? {
                return None;
            }
            Some(Dynamic::UNIT)
        },
        "clip_moves_unit" => |s| {
            let stage = s.memory().get("stage")?.as_map_ref().ok()?;
            if !s.unit().layer().animation.moves_unit && !flag(&stage, "clip_moves")?
                || flag(&stage, "clip_stays")?
            {
                return Some(Dynamic::FALSE);
            }
            if present(&stage, "root_signal")? {
                return None;
            }
            let u = s.unit();
            let way = if flag(&stage, "root_stops_late")? {
                u.way_from_start()
            } else {
                u.way_from_feet()
            };
            Some(
                (!flag(s.memory(), "follows")?
                    || difference(way.xz().length() / u.size, scalar(&stage, "root_reach")?)
                        >= -f32::EPSILON)
                    .into(),
            )
        },
        "drive" => |s| {
            let m = s.memory();
            let c = m.get("course")?.as_map_ref().ok()?;
            let start = c.get("start")?.as_map_ref().ok()?;
            if flag(m, "sets_off")? && (flag(&start, "driven")? || flag(&start, "takes_drive")?) {
                return Some(0.0_f32.into());
            }
            if flag(&start, "drives_late")? {
                Some(s.unit().layer().sequence.drive.into())
            } else {
                m.get("given_drive").cloned()
            }
        },
        "memory.stood" => |s| {
            let m = s.memory();
            let c = m.get("course")?.as_map_ref().ok()?;
            Some(
                (flag(&c, "stands")?
                    || flag(&c, "drives")? && !flag(m, "is_driven")?
                    || flag(m, "is_close")?)
                .into(),
            )
        },
        "memory.stops" => |s| {
            (!flag(s.memory(), "begins")? && equals(s.memory(), "leaves_for", "")?).then_some(Dynamic::FALSE)
        },
        "speed" => |s| {
            Some(
                if flag(s.memory(), "stood")? || flag(s.memory(), "stops")? {
                    0.
                } else {
                    number(s, "speed")?
                }
                .into(),
            )
        },
        "effect" => |s| {
            let m = s.memory();
            if flag(m, "shows_start")? || present(m, "way_out")? || flag(m, "dashes")? || flag(m, "slides")? {
                return None;
            }
            field(s, "stage", "effects")
        },
        "memory.was_free" => |s| Some((flag(s.memory(), "is_free")? && !flag(s.memory(), "begins")?).into()),
        "memory.is_free" => {
            |s| (!field(s, "course", "falls_when_free")?.as_bool().ok()?).then_some(Dynamic::FALSE)
        }
        "memory.lift" => |s| {
            let c = s.memory().get("course")?.as_map_ref().ok()?;
            let start = c.get("start")?.as_map_ref().ok()?;
            start
                .get("lifts")?
                .as_array_ref()
                .ok()?
                .is_empty()
                .then_some(Dynamic::UNIT)
        },
        "memory.was_hung" => |s| s.memory().get("hung").cloned(),
        "memory.hung" => |s| (!field(s, "course", "hangs")?.as_bool().ok()?).then_some(Dynamic::UNIT),
        "memory.is_held_up" => |s| {
            Some(
                (field(s, "course", "holds_height")?.as_bool().ok()?
                    && s.unit().vertical_speed < -f32::EPSILON)
                    .into(),
            )
        },
        "memory.climb" => |s| {
            if present(s.memory(), "was_hung")? {
                return None;
            }
            Some((s.unit().vertical_speed - number(s, "last_sway")?).into())
        },
        "vertical_speed" => |s| {
            if present(s.memory(), "hung")? {
                return None;
            }
            Some((number(s, "next_climb")? + number(s, "sway")?).into())
        },
        "memory.keeps_less" => |s| {
            (!flag(s.memory(), "has_gained_all")? || flag(s.memory(), "begins")?).then_some(Dynamic::FALSE)
        },
        "memory.power" => |s| {
            continuing(s)?;
            absent(s, "stage", "renews_power")?;
            s.memory().get("power").cloned()
        },
        _ => return None,
    })
}

fn no_impulse(s: &UnitScope, key: &str) -> Option<Dynamic> {
    let c = s.memory().get("course")?.as_map_ref().ok()?;
    let start = c.get("start")?.as_map_ref().ok()?;
    start.get(key)?.is_unit().then_some(0.0_f32.into())
}

fn damping(s: &UnitScope, key: &str) -> Option<Dynamic> {
    let value = field(s, "course", key)?.as_float().ok()?;
    Some((1. - (1. - value) * number(s, "slowing")?).into())
}

fn in_air(s: &UnitScope) -> Option<Dynamic> {
    let m = s.memory();
    let airborne = if flag(m, "is_fresh")? {
        sequence::first(s, |step| match step.and_then(|v| v.get("airborne")) {
            Some(value) if !value.is_unit() => Some(Some(value.as_bool().ok()?)),
            _ => Some(None),
        })?
    } else {
        s.unit().layer().sequence.airborne
    };
    let c = m.get("course")?.as_map_ref().ok()?;
    let motion = c.get("motion")?.as_immutable_string_ref().ok()?;
    match motion.as_str() {
        "kept"
            if present(&c, "flight")?
                && !equals(&c, "pitches", "never")?
                && equals(m, "legs_action", "soar_dash")? =>
        {
            Some((flag(m, "is_in_air")? || number(s, "next_climb")? > f32::EPSILON).into())
        }
        "kept" => match airborne {
            Some(value) => Some(value.into()),
            None => m.get("is_in_air").cloned(),
        },
        "rising" => Some((flag(m, "is_in_air")? || number(s, "next_climb")? > f32::EPSILON).into()),
        _ => Some((motion.as_str() == "air").into()),
    }
}

fn direction(s: &UnitScope) -> Option<Dynamic> {
    let m = s.memory();
    let c = m.get("course")?.as_map_ref().ok()?;
    let way = c.get("heading")?.as_immutable_string_ref().ok()?;
    let u = s.unit();
    let current = u.heading.degrees();
    if flag(m, "stays")? {
        return Some(current.into());
    }
    if present(&c, "drifts")? || present(&c, "bounces")? || way.as_str() == "homing" {
        return None;
    }
    let direction = if flag(m, "follows")?
        && flag(m, "is_turn")?
        && (way.as_str() == "target" || present(&c, "seeks")?)
    {
        heading(s)
    } else if matches!(way.as_str(), "back" | "backwards") {
        u.facing.degrees() + 180.
    } else if way.as_str() == "kept" || !flag(m, "is_turn")? {
        current
    } else {
        u.facing.degrees()
    };
    Some(direction.into())
}
