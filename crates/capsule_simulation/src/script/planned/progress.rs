//! Common updates shared by the standing, moving and airborne shot plans.
//! Each reader is installed only for the matching stock assignment. `None`
//! leaves that expression to Rhai, with the same inputs and field writer.
use super::{Dynamic, INT, Map, UnitScope, difference, flag, number, present};
use crate::angle::Heading;
use glam::Vec3Swizzles;

mod sequence;
mod travel;
pub(super) mod upper;

type Evaluate = fn(&UnitScope) -> Option<Dynamic>;

fn integer(m: &Map, key: &str) -> Option<INT> {
    m.get(key)?.as_int().ok()
}

fn scalar(m: &Map, key: &str) -> Option<f32> {
    m.get(key)?.as_float().ok()
}

fn equals(m: &Map, key: &str, text: &str) -> Option<bool> {
    Some(m.get(key)?.as_immutable_string_ref().ok()?.as_str() == text)
}

fn field(s: &UnitScope, map: &str, key: &str) -> Option<Dynamic> {
    s.memory().get(map)?.as_map_ref().ok()?.get(key).cloned()
}

fn absent(s: &UnitScope, map: &str, key: &str) -> Option<()> {
    s.memory()
        .get(map)?
        .as_map_ref()
        .ok()?
        .get(key)?
        .is_unit()
        .then_some(())
}

// Read the button extension table without cloning its list of gains.
fn mash<T>(s: &UnitScope, missing: T, read: impl FnOnce(&Map) -> Option<T>) -> Option<T> {
    let stage = s.memory().get("stage")?.as_map_ref().ok()?;
    let value = stage.get("mash")?;
    if value.is_unit() {
        Some(missing)
    } else {
        read(&*value.as_map_ref().ok()?)
    }
}

fn continuing(s: &UnitScope) -> Option<()> {
    (!flag(s.memory(), "changes")?).then_some(())
}

fn clip_time(s: &UnitScope) -> f32 {
    s.unit().clip_tempo * s.unit().layer().animation.speed()
}

fn loops(s: &UnitScope) -> bool {
    let layer = s.unit().layer();
    layer.animation.is_looping || layer.sequence.has_repeated
}

fn elapsed(s: &UnitScope, key: &str, reset: &str, step: bool) -> Option<Dynamic> {
    let m = s.memory();
    let ticks = if flag(m, reset)? { 0 } else { integer(m, key)? };
    Some(Dynamic::from_int(ticks.checked_add(INT::from(step))?))
}

fn heading(s: &UnitScope) -> f32 {
    Heading::of(s.unit().way_from_feet().xz()).in_steps().degrees()
}

pub(super) fn target_side(s: &UnitScope) -> Option<Dynamic> {
    let m = s.memory();
    let side = m.get("target_side")?;
    if !flag(m, "changes")?
        || !flag(m, "follows")?
        || flag(&*m.get("stage")?.as_map_ref().ok()?, "keeps_side")?
    {
        return Some(side.clone());
    }
    let turn = Heading::from_degrees(s.unit().facing.degrees()).turn_to(Heading::from_degrees(heading(s)));
    let limit = if side.as_immutable_string_ref().ok()?.is_empty() {
        0.
    } else {
        11.25
    };
    Some(if difference(turn, limit) > f32::EPSILON {
        "left".into()
    } else if difference(turn, -limit) < -f32::EPSILON {
        "right".into()
    } else {
        side.clone()
    })
}

fn angle(s: &UnitScope, target: f32) -> f32 {
    Heading::from_degrees(s.unit().facing.degrees())
        .turn_to(Heading::from_degrees(target))
        .abs()
}

pub(super) fn reader(name: &str) -> Option<Evaluate> {
    Some(match name {
        "memory.legs" => |s| s.memory().get("legs").cloned(),
        "memory.legs_action" => |s| s.memory().get("legs_action").cloned(),
        "memory.legs_clip" => |s| s.memory().get("legs_clip").cloned(),
        "memory.follows" => |s| Some((s.unit().known_target().is_some() && flag(s.memory(), "sees")?).into()),
        "memory.target_heading" => |s| {
            if flag(s.memory(), "glides_first")? {
                return None;
            }
            Some(heading(s).into())
        },
        "memory.wanted_facing" => |s| {
            if !flag(s.memory(), "follows")? {
                return None;
            }
            Some((number(s, "target_heading")? + field(s, "stage", "turned_by")?.as_float().ok()?).into())
        },
        "memory.was_aimed" => |s| s.memory().get("is_aimed").cloned(),
        "memory.is_aimed" => |s| {
            Some(
                (difference(number(s, "turn_rate")?, angle(s, number(s, "wanted_facing")?)) > -f32::EPSILON)
                    .into(),
            )
        },
        "memory.is_behind" => |s| {
            Some(
                (flag(s.memory(), "follows")? && difference(angle(s, heading(s)), 101.25) > f32::EPSILON)
                    .into(),
            )
        },
        "memory.is_beyond_torso" => |s| {
            let limit = field(s, "stage", "torso_reach")?.as_float().ok()? + 11.25;
            Some(
                (flag(s.memory(), "follows")? && difference(angle(s, heading(s)), limit) > f32::EPSILON)
                    .into(),
            )
        },
        "memory.torso" => |s| {
            if field(s, "stage", "torso_reach")?.as_float().ok()? != 0. {
                return None;
            }
            Some((s.unit().torso_turn * number(s, "torso_share")?).into())
        },
        "torso_turn" => |s| s.memory().get("torso").cloned(),
        "memory.button" => |s| {
            let button = field(s, "stage", "button")?;
            if button.as_immutable_string_ref().ok()?.as_str() == "own" {
                Some(
                    if s.unit().layer().role.starts_with("special") {
                        "special"
                    } else {
                        "attack"
                    }
                    .into(),
                )
            } else {
                Some(button)
            }
        },
        "memory.hears" => |s| {
            let pressed = if equals(s.memory(), "button", "special")? {
                s.input().special_pressed
            } else {
                s.input().attack_pressed
            };
            Some(
                (flag(s.memory(), "is_pressed")?
                    || pressed
                        && s.unit().layer().ticks > 0
                        && field(s, "stage", "listens")?.as_bool().ok()?)
                .into(),
            )
        },
        "memory.touched_ticks" => |s| {
            let unit = s.unit();
            if unit.has_just_touched_afar
                || unit
                    .layer()
                    .swing
                    .as_ref()
                    .is_some_and(|swing| swing.has_touched())
            {
                Some(integer(s.memory(), "touched_ticks")?.checked_add(1)?.into())
            } else {
                Some(Dynamic::from_int(0))
            }
        },
        "memory.touches" => |s| {
            // The script sees the layer currently acting, not the other
            // layer's melee contact during a moving upper-body shot.
            let unit = s.unit();
            let touched = unit.has_just_touched_afar
                || unit
                    .layer()
                    .swing
                    .as_ref()
                    .is_some_and(|swing| swing.has_just_touched());
            Some(
                integer(s.memory(), "touches")?
                    .checked_add(INT::from(touched))?
                    .into(),
            )
        },
        "memory.was_lifted" => |s| Some((flag(s.memory(), "was_lifted")? || !s.unit().grounded).into()),
        "memory.last_numbers" => |s| {
            if flag(s.memory(), "changes")? {
                Some(Dynamic::UNIT)
            } else {
                s.memory().get("numbers").cloned()
            }
        },
        "memory.last_signs" => |s| s.memory().get("signs").cloned(),
        "memory.numbers" => |s| {
            let u = s.unit();
            let seq = &u.layer().sequence;
            Some(Dynamic::from_map(Map::from([
                ("mark".into(), seq.mark.into()),
                ("link".into(), seq.link.into()),
                ("body_mark".into(), u.body.sequence.mark.into()),
                ("drive".into(), seq.drive.into()),
                ("torso".into(), u.torso_turn.into()),
            ])))
        },
        "memory.new_presses" => |s| {
            let all = INT::from(s.input().presses);
            let presses = mash(s, all, |table| {
                if !present(table, "button")? {
                    Some(all)
                } else if equals(table, "button", "special")? {
                    Some(INT::from(s.input().special_pressed))
                } else {
                    Some(INT::from(s.input().attack_pressed))
                }
            })?;
            Some(presses.into())
        },
        "memory.is_new_count" => {
            |s| Some((flag(s.memory(), "changes")? && !mash(s, false, |t| flag(t, "goes_on"))?).into())
        }
        "memory.had_gained" => |s| {
            Some(if flag(s.memory(), "is_new_count")? {
                0.0_f32.into()
            } else {
                s.memory().get("gained")?.clone()
            })
        },
        "memory.had_presses" => |s| {
            Some(if flag(s.memory(), "is_new_count")? {
                Dynamic::from_int(0)
            } else {
                s.memory().get("presses")?.clone()
            })
        },
        "memory.most_gained" => |s| Some(mash(s, 0., |t| scalar(t, "most"))?.into()),
        "memory.extra_ticks" => |s| {
            Some(if mash(s, true, |t| present(t, "loop_parts"))? {
                0_f32.into()
            } else {
                s.memory().get("gained")?.clone()
            })
        },
        "memory.extra_loops" => |s| (!mash(s, false, |t| present(t, "loop_parts"))?).then_some(0_f32.into()),
        "memory.gained" => |s| {
            let before = number(s, "had_gained")?;
            let presses = integer(s.memory(), "new_presses")?;
            if presses == 0 {
                return Some(before.into());
            }
            let gained = mash(s, before, |t| {
                let gains = t.get("gains")?.as_array_ref().ok()?;
                let gain = if gains.len() == 1 {
                    gains[0].as_float().ok()? * presses as f32
                } else {
                    let previous = usize::try_from(integer(s.memory(), "had_presses")?).ok()?;
                    gains.get(previous).or_else(|| gains.last())?.as_float().ok()?
                };
                Some((before + gain).min(number(s, "most_gained")?))
            })?;
            Some(gained.into())
        },
        "memory.presses" => |s| {
            let m = s.memory();
            Some(
                integer(m, "had_presses")?
                    .checked_add(INT::from(integer(m, "new_presses")? != 0))?
                    .into(),
            )
        },
        "memory.has_gained_all" => |s| {
            Some(
                mash(s, false, |_| {
                    let most = number(s, "most_gained")?;
                    Some(
                        difference(most, number(s, "had_gained")?) > f32::EPSILON
                            && difference(number(s, "gained")?, most) > -f32::EPSILON,
                    )
                })?
                .into(),
            )
        },
        "memory.loops" => |s| elapsed(s, "loops", "changes", loops(s)),
        "memory.is_over" => |s| Some(s.unit().layer().sequence.is_finished.into()),
        "memory.finished_ticks" => |s| {
            Some(
                if flag(s.memory(), "is_over")? {
                    number(s, "finished_ticks")? + clip_time(s)
                } else {
                    0.
                }
                .into(),
            )
        },
        "memory.going_speed" => |s| {
            Some(
                if flag(s.memory(), "stood")? {
                    number(s, "speed")?
                } else {
                    s.unit().speed
                }
                .into(),
            )
        },
        "memory.is_held" => |s| {
            Some(
                if equals(s.memory(), "button", "special")? {
                    s.input().special
                } else {
                    s.input().attack
                }
                .into(),
            )
        },
        "memory.loop_sound" => |s| {
            if s.unit().layer().ticks > 0 && loops(s) {
                field(s, "stage", "loop_sound")
            } else {
                Some(Dynamic::UNIT)
            }
        },
        "memory.unaimed_ticks" => |s| {
            let mut ticks = if flag(s.memory(), "changes")? {
                0.
            } else {
                number(s, "unaimed_ticks")?
            };
            if !flag(s.memory(), "is_aimed")? {
                ticks += clip_time(s);
            }
            Some(ticks.into())
        },
        "memory.is_blocked" => |s| {
            Some(
                (s.unit().layer().ticks > 0
                    && difference(0.5 * s.unit().speed, s.unit().last_movement.length()) > f32::EPSILON)
                    .into(),
            )
        },
        // In the stock expression the leading if is a statement, followed
        // by unary + on the second if. This is a flag, not an accumulator.
        "memory.blocked_ticks" => |s| {
            if !flag(s.memory(), "changes")? {
                integer(s.memory(), "blocked_ticks")?;
            }
            Some(Dynamic::from_int(INT::from(flag(s.memory(), "is_blocked")?)))
        },
        "memory.touches_floor" => {
            |s| Some((s.unit().grounded || s.unit().floor_gap.abs() <= f32::EPSILON).into())
        }
        "memory.ends_as" => |s| {
            let m = s.memory();
            Some(
                if flag(m, "touches_floor")?
                    && !equals(m, "legs", "airborne")?
                    && !equals(m, "legs", "boosting")?
                {
                    "idle"
                } else {
                    "fall"
                }
                .into(),
            )
        },
        "memory.attack_recovery" => |s| {
            if present(s.memory(), "way_out")? {
                let exit = s.memory().get("way_out")?.as_map_ref().ok()?;
                if present(&exit, "recovery")? {
                    return exit.get("recovery").cloned();
                }
            }
            field(s, "plan", "recovery")
        },
        "memory.trail" => |s| {
            absent(s, "stage", "trail")?;
            Some(Dynamic::UNIT)
        },
        "memory.over" => |s| {
            if flag(s.memory(), "changes")? {
                let stage = s.memory().get("stage")?.as_map_ref().ok()?;
                let start = stage.get("start")?.as_map_ref().ok()?;
                if present(&start, "over")? {
                    return None;
                }
            }
            s.memory().get("leaves_for").cloned()
        },
        "memory.last_target_side" => |s| s.memory().get("target_side").cloned(),
        "memory.sequence" => sequence::name,
        "memory.time" => sequence::time,
        "memory.goes_on_alike" => |s| (s.unit().layer().sequence.mark >= 0).then_some(Dynamic::FALSE),
        "sequence" => |s| s.memory().get("sequence").cloned(),
        "clip" | "step_clip" | "legs_clip" | "spend" => |s| {
            continuing(s)?;
            Some("".into())
        },
        "memory.blend_ticks" => |s| {
            continuing(s)?;
            Some(Dynamic::from_int(-1))
        },
        "blend_ticks" => |s| s.memory().get("blend_ticks").cloned(),
        "waits" => |s| {
            continuing(s)?;
            Some(Dynamic::UNIT)
        },
        "weapon" => |s| {
            continuing(s)?;
            Some(Dynamic::from_int(s.unit().layer().sequence.weapon.into()))
        },
        "goes_on" | "plays_at_once" => |s| {
            continuing(s)?;
            Some(Dynamic::FALSE)
        },
        "memory.is_waiting" => |s| {
            let m = s.memory();
            Some(
                (flag(m, "changes")?
                    && s.unit().layer().ticks > 0
                    && !flag(m, "is_late")?
                    && !flag(&*m.get("way_out")?.as_map_ref().ok()?, "moves_at_once")?)
                .into(),
            )
        },
        "mark" => |s| {
            continuing(s)?;
            Some(s.unit().layer().sequence.mark.into())
        },
        "link" => |s| {
            continuing(s)?;
            Some(s.unit().layer().sequence.link.into())
        },
        "start_frame" => |s| {
            continuing(s)?;
            Some((-1.0_f32).into())
        },
        "memory.is_new" => |s| Some((!equals(s.memory(), "sequence", "")?).into()),
        "memory.said" => sequence::said,
        "memory.is_lifted_by_link" => |s| s.memory().get("was_linked").cloned(),
        "memory.is_marked" => |s| pace_signal(s, false),
        "memory.is_linked" => |s| pace_signal(s, true),
        "memory.was_linked" => |s| s.memory().get("is_linked").cloned(),
        "memory.linked_ticks" => |s| elapsed(s, "linked_ticks", "is_new", flag(s.memory(), "is_linked")?),
        "memory.marked_ticks" => |s| elapsed(s, "marked_ticks", "is_new", flag(s.memory(), "is_marked")?),
        "memory.has_news" => |s| {
            let seq = &s.unit().layer().sequence;
            let m = s.memory();
            Some(
                (seq.mark != integer(m, "last_mark")?
                    || seq.link != integer(m, "last_link")?
                    || flag(m, "is_over")? && !flag(m, "was_over")?
                    || loops(s))
                .into(),
            )
        },
        "memory.last_mark" => |s| Some(s.unit().layer().sequence.mark.into()),
        "memory.last_link" => |s| Some(s.unit().layer().sequence.link.into()),
        "memory.was_over" => |s| s.memory().get("is_over").cloned(),
        "memory.is_opening" => |s| {
            Some(
                (flag(s.memory(), "is_opening")?
                    && (!flag(s.memory(), "changes")? || s.unit().layer().ticks == 0))
                    .into(),
            )
        },
        "memory.is_pressed" => |s| {
            if flag(s.memory(), "changes")? && s.unit().layer().ticks > 0 {
                if flag(&*s.memory().get("way_out")?.as_map_ref().ok()?, "pressed")? {
                    return Some(Dynamic::FALSE);
                }
                if flag(s.memory(), "is_late")? && (s.input().special_pressed || s.input().attack_pressed) {
                    return None;
                }
            }
            s.memory().get("hears").cloned()
        },
        "blended_pace" => |s| (!flag(s.memory(), "is_new")?).then_some(Dynamic::UNIT),
        "pace" => pace,
        "memory.twirls" => |s| {
            absent(s, "stage", "twirl")?;
            Some(Dynamic::FALSE)
        },
        "memory.twirl_ticks" => |s| {
            Some(
                integer(s.memory(), "twirl_ticks")?
                    .checked_add(INT::from(flag(s.memory(), "twirls")?))?
                    .into(),
            )
        },
        "joint_turns" => |s| (!flag(s.memory(), "twirls")?).then(|| Dynamic::from_map(Map::new())),
        "stance" => |s| {
            Some(if field(s, "stage", "lets_act")?.as_bool().ok()? {
                if s.unit().grounded {
                    "standing".into()
                } else {
                    "airborne".into()
                }
            } else {
                s.unit().body.stance.clone().into()
            })
        },
        "jets" => |s| {
            continuing(s)?;
            absent(s, "stage", "landed_jets")?;
            Some(Dynamic::UNIT)
        },
        "holds_gun" => |s| field(s, "stage", "holds_gun"),
        "gun" => |s| {
            let stage = s.memory().get("stage")?.as_map_ref().ok()?;
            let gun = if present(&stage, "gun")? {
                stage.get("gun")?.clone()
            } else {
                field(s, "plan", "gun")?
            };
            Some(
                if gun.is_unit() || flag(&stage, "is_gun_signalled")? && !s.unit().layer().sequence.aims {
                    "".into()
                } else {
                    gun
                },
            )
        },
        "halts" => |s| {
            let stage = s.memory().get("stage")?.as_map_ref().ok()?;
            let halts = stage.get("halts")?.as_array_ref().ok()?;
            let held = s.memory().get("held_back")?.as_array_ref().ok()?;
            Some(Dynamic::from_array(
                halts.iter().chain(held.iter()).cloned().collect(),
            ))
        },
        "waist_pitch" => |s| {
            let c = s.memory().get("course")?.as_map_ref().ok()?;
            if flag(&c, "bends")? {
                return s.memory().get("pitch").cloned();
            }
            (!present(&c, "nods")?).then(|| (-s.unit().waist.pitch).into())
        },
        "memory.slides" => |s| {
            let raises = field(s, "plan", "raises_dust")?;
            let raises = if raises.is_unit() {
                !flag(s.memory(), "is_in_air")?
            } else {
                raises.as_bool().ok()?
            };
            Some(
                (raises
                    && flag(s.memory(), "raises_dust")?
                    && difference(s.unit().speed, number(s, "dust_speed")?) > f32::EPSILON)
                    .into(),
            )
        },
        "memory.is_freed" => |s| {
            let m = s.memory();
            let u = s.unit();
            Some(
                (!flag(m, "begins")?
                    && (flag(m, "is_freed")?
                        || field(s, "course", "touch_frees")?.as_bool().ok()?
                            && (u.has_just_touched_afar
                                || u.layer().swing.as_ref().is_some_and(|swing| swing.has_touched()))))
                .into(),
            )
        },
        "is_hidden" => |s| field(s, "stage", "is_hidden"),
        "hides_shadow" => |s| field(s, "stage", "hides_shadow"),
        "is_passing" => |s| field(s, "stage", "passes_units"),
        "is_untouchable" => |s| field(s, "stage", "is_untouchable"),
        "memory.held_back" => |s| {
            continuing(s)?;
            s.memory().get("held_back").cloned()
        },
        "held_sound" => |s| {
            let held = field(s, "first_sounds", "held")?;
            if held.is_unit() {
                field(s, "stage", "held_sound")
            } else {
                Some(held)
            }
        },
        "sound" => |s| {
            let first = field(s, "first_sounds", "short")?;
            if !first.is_unit() {
                return Some(first);
            }
            if flag(s.memory(), "twirls")? {
                return None;
            }
            s.memory().get("loop_sound").cloned()
        },
        "memory.volley_ticks" => |s| {
            absent(s, "stage", "volley")?;
            Some(Dynamic::from_int(0))
        },
        "memory.volley" => {
            |s| (integer(s.memory(), "volley_ticks")? == 0).then(|| Dynamic::from_array(vec![]))
        }
        "glow" => |s| {
            if flag(s.memory(), "shows_start")? {
                return None;
            }
            field(s, "stage", "glow")
        },
        "memory.has_dashed" => {
            |s| Some((flag(s.memory(), "has_dashed")? || flag(s.memory(), "dashes")?).into())
        }
        "memory.has_shot" => |s| {
            let m = s.memory();
            Some(
                (flag(m, "has_shot")?
                    || flag(m, "changes")? && s.unit().layer().role.starts_with("shot") && fires(m)?)
                .into(),
            )
        },
        "memory.shots_left" => |s| {
            let m = s.memory();
            let left = m.get("shots_left")?;
            if left.is_unit() || !flag(m, "changes")? || !fires(m)? {
                return Some(left.clone());
            }
            let n = if s.unit().ammunition.get("shot")?.count <= 1 {
                0
            } else {
                left.as_int().ok()?.checked_sub(1)?.max(0)
            };
            Some(Dynamic::from_int(n))
        },
        _ => return travel::reader(name),
    })
}

fn fires(m: &Map) -> Option<bool> {
    let stage = m.get("stage")?.as_map_ref().ok()?;
    let start = stage.get("start")?.as_map_ref().ok()?;
    present(&start, "fires")
}

fn pace_signal(s: &UnitScope, link: bool) -> Option<Dynamic> {
    let m = s.memory();
    let said = m.get("said")?.as_map_ref().ok()?;
    if integer(&said, if link { "link" } else { "mark" })? == 0 {
        return Some(Dynamic::FALSE);
    }
    let stage = m.get("stage")?.as_map_ref().ok()?;
    let pace = stage.get("pace")?.as_map_ref().ok()?;
    if link && !present(&pace, "linked")? {
        return Some(Dynamic::FALSE);
    }
    let key = if link { "linked_ticks" } else { "marked_ticks" };
    // Mixed integer/float duration comparisons stay in the script.
    (!present(&pace, key)? || flag(m, "is_new")?).then_some(Dynamic::TRUE)
}

fn pace(s: &UnitScope) -> Option<Dynamic> {
    let m = s.memory();
    let stage = m.get("stage")?.as_map_ref().ok()?;
    let p = stage.get("pace")?.as_map_ref().ok()?;
    let blending = s.unit().layer().animation.is_blending();
    let marked = flag(m, "is_marked")?;
    let name = if flag(m, "is_linked")? {
        "linked"
    } else if marked && !flag(m, "is_aimed")? && present(&p, "unaimed")? {
        "unaimed"
    } else if marked && integer(&*m.get("said")?.as_map_ref().ok()?, "mark")? < 0 && present(&p, "ended")? {
        "ended"
    } else if marked && present(&p, "marked")? && !(flag(&p, "after_blending")? && blending) {
        "marked"
    } else if !flag(m, "is_new")? && !blending && present(&p, "blended")? {
        "blended"
    } else if scalar(&p, "loop_gain")? != 0. && !flag(m, "changes")? {
        return None;
    } else if present(&p, "blind")? && !flag(m, "follows")? {
        "blind"
    } else {
        "usual"
    };
    p.get(name).cloned()
}
