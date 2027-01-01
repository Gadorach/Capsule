//! Common motion while an attack stage continues. Initial impulses, unusual
//! movement and unrecognised values fall back to the complete Rhai expression.
use super::{Dynamic, Map, UnitScope, flag, number, present};
use crate::angle::Heading;
use glam::Vec3Swizzles;

fn scalar(map: &Map, key: &str) -> Option<f32> {
    map.get(key)?.as_float().ok()
}

pub(super) fn speed(s: &UnitScope) -> Option<Dynamic> {
    let m = s.memory();
    let c = m.get("course")?.as_map_ref().ok()?;
    let speed = if flag(m, "stood")? {
        number(s, "speed")?
    } else {
        s.unit().speed
    };
    if flag(m, "stays")? {
        return Some(speed.into());
    }
    if flag(m, "sets_off")?
        || flag(&c, "limited")?
        || present(&c, "drifts")?
        || present(&c, "bounces")?
        || present(&c, "run_share")?
        || present(&c, "seeks")?
        || s.unit().has_just_touched()
    {
        return None;
    }
    if flag(m, "is_flying")? {
        return straight_flight(s, libm::cosf);
    }
    if (flag(&c, "drives")? && !flag(m, "is_driven")?) || flag(m, "is_close")? {
        return Some(speed.into());
    }
    let kept = number(s, "speed_share")?
        * number(s, "damping")?
        * number(s, "near_share")?
        * number(s, "ground_damping")?
        * (1. - (1. - scalar(&c, "braking")?) * number(s, "slowing")?);
    let speed = (speed * kept).max(scalar(&c, "least_speed")?);
    Some(
        if present(&c, "highest_speed")? {
            speed.min(scalar(&c, "highest_speed")?)
        } else {
            speed
        }
        .into(),
    )
}

fn straight_flight(s: &UnitScope, component: fn(f32) -> f32) -> Option<Dynamic> {
    if present(s.memory(), "flight_way")? {
        return None;
    }
    Some((number(s, "flight_speed")? * component(number(s, "pitch")?.to_radians())).into())
}

pub(super) fn next_climb(s: &UnitScope) -> Option<Dynamic> {
    let m = s.memory();
    let climb = number(s, "climb")?;
    if flag(m, "stays")? {
        return Some(climb.into());
    }
    if present(m, "hung")? || flag(m, "is_held_up")? {
        return Some(0_f32.into());
    }
    if flag(m, "stops")? {
        return Some(climb.min(0.).into());
    }
    if flag(m, "begins")? || flag(m, "sets_off")? {
        return None;
    }
    let c = m.get("course")?.as_map_ref().ok()?;
    if present(&c, "run_share")?
        || present(&c, "bounces")?
        || present(&c, "seeks")?
        || present(&c, "climbs")?
        || flag(&c, "limited")?
        || flag(&c, "touch_holds_up")?
        || present(&c, "linked_lift")?
    {
        return None;
    }
    if flag(m, "is_flying")? {
        return straight_flight(s, libm::sinf);
    }
    let near = if flag(&c, "near_damps_height")? {
        number(s, "near_share")?
    } else {
        1.
    };
    let mut speed = climb * (number(s, "speed_share")? * number(s, "damping")? * near);
    if flag(m, "is_free")? && !flag(m, "was_free")? && flag(&c, "cuts_rise")? {
        speed = speed.min(0.);
    }
    if present(&c, "fall_limit")? {
        speed = speed.max(-scalar(&c, "fall_limit")?);
    }
    Some(speed.into())
}

pub(super) fn acceleration(s: &UnitScope) -> Option<Dynamic> {
    let m = s.memory();
    if flag(m, "stays")? {
        return Some(s.unit().acceleration.into());
    }
    if flag(m, "begins")? || flag(m, "sets_off")? {
        return None;
    }
    let c = m.get("course")?.as_map_ref().ok()?;
    let kept = if flag(&c, "keeps_acceleration")? {
        1.
    } else {
        number(s, "damping")? * number(s, "ground_damping")?
    };
    Some((s.unit().acceleration * number(s, "speed_share")? * kept).into())
}

pub(super) fn gravity(s: &UnitScope) -> Option<Dynamic> {
    let m = s.memory();
    if flag(m, "stays")? {
        return Some(s.unit().gravity.into());
    }
    if present(m, "hung")? || flag(m, "is_held_up")? {
        return Some(0_f32.into());
    }
    if flag(m, "is_free")?
        || flag(m, "begins")?
        || flag(m, "sets_off")?
        || present(m, "was_hung")?
        || flag(m, "keeps_less")?
    {
        return None;
    }
    Some((s.unit().gravity * number(s, "speed_share")?).into())
}

fn approach(from: f32, to: f32, rate: f32) -> Dynamic {
    Heading::from_degrees(from)
        .approached(Heading::from_degrees(to), rate)
        .degrees()
        .into()
}

pub(super) fn facing(s: &UnitScope) -> Option<Dynamic> {
    let m = s.memory();
    if flag(m, "begins")? || flag(m, "changes")? || flag(m, "stays")? || present(m, "settling")? {
        return None;
    }
    let c = m.get("course")?.as_map_ref().ok()?;
    if scalar(&c, "spin")? != 0.
        || scalar(&c, "free_spin")? != 0.
        || present(&c, "steers")?
        || scalar(&c, "straightens")? > 0.
        || flag(&c, "turns_one_way")?
    {
        return None;
    }
    let facing = s.unit().facing.degrees();
    if !flag(m, "is_turning")? {
        return Some(facing.into());
    }
    if !flag(m, "follows")? {
        return None;
    }
    if !flag(m, "sees")? || !flag(m, "is_turn")? {
        return Some(facing.into());
    }
    let wanted = number(s, "target_heading")? + scalar(&c, "turned_by")?;
    Some(approach(facing, wanted, number(s, "turn_rate")?))
}

pub(super) fn pitch(s: &UnitScope) -> Option<Dynamic> {
    let m = s.memory();
    let c = m.get("course")?.as_map_ref().ok()?;
    let unit = s.unit();
    let clip = &unit.layer().sequence;
    let mut kept = 1.;
    if !flag(m, "begins")? && !flag(m, "stays")? {
        kept = scalar(&c, "pitch_damping")?;
        if unit.grounded {
            kept *= scalar(&c, "ground_pitch_damping")?;
        }
        if clip.mark < 0 {
            kept *= scalar(&c, "marked_pitch_damping")?;
        }
        if !clip.aims {
            kept *= scalar(&c, "unaimed_pitch_damping")?;
        }
    }
    let plan = m.get("plan")?.as_map_ref().ok()?;
    if flag(&plan, "halves_tilt")? {
        kept *= 0.5;
    }
    let angle = Heading::from_degrees(number(s, "pitch")? * kept + scalar(&c, "tumbles")?);
    let pitch = Heading::default().turn_to(angle);
    if scalar(&c, "climb_tilt")? > 0. {
        return None;
    }
    let kind = c.get("pitches")?.as_immutable_string_ref().ok()?;
    let pitches = match kind.as_str() {
        "always" => true,
        "aims" => clip.aims && !flag(m, "is_freed")?,
        "tilts" => clip.tilts,
        "held" => s.input().attack,
        _ => false,
    };
    if !pitches
        || !flag(m, "is_turn")?
        || flag(m, "stays")?
        || m.get("course_ticks")?.as_int().ok()? <= c.get("first_turn")?.as_int().ok()?
    {
        return Some(pitch.into());
    }
    if !flag(m, "follows")? {
        return Some((pitch * 0.9).into());
    }
    if present(&c, "pitch_share")? || present(&c, "dives_before")? || present(&c, "pitch_reach")? {
        return None;
    }
    let way = if flag(&c, "tilts")? || kind.as_str() == "tilts" {
        unit.way_from_hips()
    } else {
        unit.way_from_aim()
    };
    let target = libm::atan2f(way.y, way.xz().length()).to_degrees();
    Some(approach(pitch, target, number(s, "turn_rate")?))
}
