//! Optional native evaluation of frequently repeated, pure battle expressions.
//! Only the result is specialized. Assignment order and field writers are still
//! those of the script, including their validation and side effects.
use super::{AssignmentList, ScriptEngine, ScriptError, UnitScope};
use crate::angle::Heading;
use crate::unit::UnitState;
use capsule_content::definition::{RulesDefinition, action::Assignments, borg::BorgDefinition};
use glam::Vec3Swizzles;
use rhai::{Array, Dynamic, INT, Map};

type Evaluate = fn(&UnitScope, &BorgDefinition) -> Option<Dynamic>;

pub(crate) struct UnitUpdates {
    scripts: AssignmentList,
    native: Vec<Option<Evaluate>>,
}

#[derive(serde::Deserialize)]
struct Stock {
    transitions: std::collections::BTreeMap<String, capsule_content::definition::RuleTransition>,
    tick: Assignments,
    follow: Assignments,
    time: Assignments,
    on_touch: Assignments,
    hit_worth: Assignments,
    hit_damage: Assignments,
    obstacle_damage: Assignments,
    on_hit: Assignments,
    on_guard: Assignments,
    reaction: Assignments,
    on_strike: Assignments,
}

impl UnitUpdates {
    pub(crate) fn new(scripts: AssignmentList) -> Self {
        Self {
            scripts,
            native: Vec::new(),
        }
    }

    pub(crate) fn optimize(
        rules: &RulesDefinition,
        engine: &mut ScriptEngine,
        tick: &mut Self,
        follow: &mut Self,
        time: &mut Self,
    ) -> bool {
        // A cache from another revision, or an edited rule, must never silently
        // acquire different behaviour just because its targets have the same names.
        let Ok(stock) =
            toml::from_str::<Stock>(include_str!("../../../../content/definitions/rules/battle.toml"))
        else {
            return false;
        };
        if rules.tick == stock.tick && rules.follow == stock.follow && rules.time == stock.time {
            engine.native_transitions = rules.transitions == stock.transitions;
            engine.native_hits = rules.on_touch == stock.on_touch
                && rules.hit_worth == stock.hit_worth
                && rules.hit_damage == stock.hit_damage
                && rules.obstacle_damage == stock.obstacle_damage
                && rules.on_hit == stock.on_hit
                && rules.on_guard == stock.on_guard
                && rules.reaction == stock.reaction
                && rules.on_strike == stock.on_strike;
            tick.install(&stock.tick, tick_value);
            follow.install(&stock.follow, follow_value);
            time.install(&stock.time, time_value);
            return true;
        }
        false
    }

    fn install(&mut self, source: &Assignments, find: fn(&str) -> Option<Evaluate>) {
        self.native = source.0.iter().map(|(name, _)| find(name)).collect();
    }

    pub(crate) fn apply(
        &self,
        engine: &ScriptEngine,
        scope: &mut UnitScope,
        borg: &BorgDefinition,
    ) -> Result<(), ScriptError> {
        if self.native.is_empty() {
            return self.scripts.apply(engine, scope);
        }
        for (assignment, evaluate) in self.scripts.0.iter().zip(&self.native) {
            // Unusual states, e.g. a custom weapon or a nonstandard memory
            // value, take the original path, including the original errors.
            if let Some(value) = evaluate.and_then(|f| f(scope, borg)) {
                assignment.assign(scope, value)?;
            } else {
                assignment.apply(engine, scope)?;
            }
        }
        Ok(())
    }
}

pub(super) fn flag(scope: &UnitScope, key: &str) -> Option<bool> {
    scope.memory().get(key)?.as_bool().ok()
}

pub(super) fn counter(scope: &UnitScope, key: &str) -> Option<INT> {
    scope.memory().get(key)?.as_int().ok()
}

pub(super) fn number(scope: &UnitScope, key: &str) -> Option<f32> {
    scope.memory().get(key)?.as_float().ok()
}

// Rhai's checked float operators compare a relative difference, except at
// zero. In particular a value one rounding step from a threshold can compare
// equal. Preserve that behaviour at attack ranges and size changes.
pub(crate) fn difference(a: f32, b: f32) -> f32 {
    if a * b == 0.0 {
        a - b
    } else {
        (a - b) / a.abs().max(b.abs())
    }
}

#[cfg(test)]
#[test]
fn range_thresholds_match_rhai() {
    let engine = capsule_script::engine::portable_engine();
    for limit in [0.0_f32, 1.0, 100.0, 1024.0] {
        for value in [
            limit.next_down(),
            limit,
            limit.next_up(),
            limit + 1.0,
            f32::EPSILON / 2.,
            f32::EPSILON,
        ] {
            let mut scope = rhai::Scope::new();
            scope.push("value", value).push("limit", limit);
            let actual = difference(limit, value);
            for (script, expected) in [
                ("value <= limit", actual > -f32::EPSILON),
                ("value < limit", actual > f32::EPSILON),
                ("value == limit", actual.abs() <= f32::EPSILON),
            ] {
                let interpreted = engine.eval_with_scope::<bool>(&mut scope, script).unwrap();
                assert_eq!(interpreted, expected, "{script}, {value} vs {limit}");
            }
        }
    }
}

fn listed(scope: &UnitScope, key: &str, name: &str) -> Option<bool> {
    let values = scope.memory().get(key)?.as_array_ref().ok()?;
    for value in values.iter() {
        if value.as_immutable_string_ref().ok()?.as_str() == name {
            return Some(true);
        }
    }
    Some(false)
}

fn attacking(unit: &UnitState) -> bool {
    matches!(unit.body.stance.as_str(), "striking" | "shooting" | "attacking")
}

fn upper(unit: &UnitState) -> bool {
    unit.upper.as_ref().is_some_and(|layer| !layer.action.is_empty())
}

fn charging(scope: &UnitScope, field: &str) -> Option<bool> {
    let charges = scope.memory().get("charges")?.as_map_ref().ok()?;
    for charge in charges.values() {
        if charge.as_map_ref().ok()?.get(field)?.as_bool().ok()? {
            return Some(true);
        }
    }
    Some(false)
}

fn released(scope: &UnitScope, name: &str) -> Option<Dynamic> {
    let charges = scope.memory().get("charges")?.as_map_ref().ok()?;
    let Some(charge) = charges.get(name) else {
        return Some(Dynamic::FALSE);
    };
    Some(
        charge
            .as_map_ref()
            .ok()?
            .get("is_released")?
            .as_bool()
            .ok()?
            .into(),
    )
}

// Preserve the script's map schema: attack plans, effects and AI all read it.
// Work on a private copy so an unexpected value can fall back to Rhai.
fn weapon_charges(scope: &UnitScope, borg: &BorgDefinition) -> Option<Dynamic> {
    let state = scope.unit();
    let step = state.tempo * state.elapsed_ticks as f32;
    let previous = scope.memory().get("charges")?.as_map_ref().ok()?;
    let mut next = Map::new();
    for (name, charged, held) in [
        ("shot", "shot_charged", scope.input().attack),
        ("special", "special_charged", scope.input().special),
    ] {
        let Some(full) = borg.weapons.get(name).and_then(|w| w.charge) else {
            continue;
        };
        let old = previous.get(name)?.as_map_ref().ok()?;
        if old.len() != 6 {
            return None;
        }
        let mut ticks = old.get("held_ticks")?.as_float().ok()?;
        let mut gathered = old.get("gathered")?.as_float().ok()?;
        let kept = state.layer().role.starts_with(charged) || listed(scope, "closed", charged)?;
        let released = !kept && !held && difference(gathered, full) > -f32::EPSILON;
        let mut gathering = false;
        let mut ready = false;
        if kept {
            ticks = 0.0;
            gathered = 0.0;
        } else if !held {
            ticks = 0.0;
            gathered = (gathered - 2.0 * step).max(0.0);
        } else if difference(10.0, ticks) > f32::EPSILON {
            ticks += state.elapsed_ticks as f32;
        } else {
            gathered = (gathered + if state.is_bursting { 10.0 * step } else { step }).min(full);
            gathering = true;
            ready = difference(gathered, full) > -f32::EPSILON;
        }
        let duration = if ready {
            old.get("full_ticks")?.as_int().ok()?.checked_add(1)?
        } else {
            0
        };
        let values = Map::from([
            ("held_ticks".into(), ticks.into()),
            ("gathered".into(), gathered.into()),
            ("is_gathering".into(), gathering.into()),
            ("is_full".into(), ready.into()),
            ("is_released".into(), released.into()),
            ("full_ticks".into(), duration.into()),
        ]);
        next.insert(name.into(), Dynamic::from_map(values));
    }
    Some(Dynamic::from_map(next))
}

fn closed_next(s: &UnitScope, borg: &BorgDefinition) -> Option<Dynamic> {
    let unit = s.unit();
    let mut closed = Array::new();
    let append = |closed: &mut Array, names: &toml::Value| {
        for name in names.as_array()? {
            closed.push(Dynamic::from(name.as_str()?.to_owned()));
        }
        Some(())
    };
    if let Some(names) = borg.extra.get("always_closed") {
        append(&mut closed, names)?;
    }
    if unit.double.is_some()
        && let Some(names) = borg.extra.get("closed_with_double")
    {
        append(&mut closed, names)?;
    }
    // Rhai iterates maps in key order. A missing part and a separate empty
    // ammunition slot can close the same button twice, which the digest sees.
    for (key, all) in [("closed_without", false), ("closed_when_lost", true)] {
        let Some(rules) = borg.extra.get(key) else {
            continue;
        };
        let mut rules = rules.as_table()?.iter().collect::<smallvec::SmallVec<[_; 4]>>();
        rules.sort_unstable_by_key(|(name, _)| *name);
        for (name, needs) in rules {
            let mut lost = true;
            for needed in needs.as_array()? {
                let needed = needed.as_str()?;
                let missing = unit.missing_parts().any(|part| part == needed);
                lost &= missing;
                if !all && (missing || unit.ammunition.get(needed).is_some_and(|v| v.count == 0)) {
                    closed.push(Dynamic::from(name.clone()));
                }
            }
            if all && lost {
                closed.push(Dynamic::from(name.clone()));
            }
        }
    }
    if let Some(during) = borg.extra.get("closed_during")
        && let Some(names) = during.as_table()?.get(unit.layer().role.as_str())
    {
        append(&mut closed, names)?;
    }
    if let Some(names) = borg.extra.get("closed_while_powered")
        && number(s, "power")? > f32::EPSILON
    {
        append(&mut closed, names)?;
    }
    if unit.time_is_stopped
        && let Some(names) = borg.extra.get("closed_while_stopped")
    {
        append(&mut closed, names)?;
    }
    Some(Dynamic::from_array(closed))
}

#[cfg(test)]
#[test]
fn closure_order_and_duplicate_buttons_match_the_script() {
    use crate::unit::still_borg::STILL_BORG;
    let settings = r#"
        [extra]
        always_closed = ["near"]
        closed_without = { special = ["arm", "gun"], shot = ["gun"] }
        closed_when_lost = { both = ["arm", "gun"] }
        closed_during = { run = ["dash"] }
        closed_while_powered = ["power"]
        closed_while_stopped = ["time"]
    "#;
    let borg: BorgDefinition = toml::from_str(&format!("{STILL_BORG}\n{settings}")).unwrap();
    let engine = ScriptEngine::new();
    let mut scope = UnitScope::new(
        &engine,
        UnitState::default(),
        rhai::serde::to_dynamic(&borg).unwrap(),
        Dynamic::UNIT,
    );
    let stock: Stock =
        toml::from_str(include_str!("../../../../content/definitions/rules/battle.toml")).unwrap();
    let (field, text) = stock
        .tick
        .0
        .iter()
        .find(|(key, _)| key == "memory.closed_next")
        .unwrap();
    let place = super::ScriptPlace {
        definition: capsule_content::layer::DefinitionKey {
            kind: capsule_content::definition::DefinitionKind::Rules,
            id: "battle".parse().unwrap(),
        },
        field: field.clone(),
    };
    let expression = engine
        .expression(text, place, super::AssignmentSubject::Unit)
        .unwrap();
    scope.unit_mut().body.role = "run".into();
    scope.unit_mut().time_is_stopped = true;
    scope.remember("power", 1_f32.into());
    for part in ["arm", "gun"] {
        scope.unit_mut().lose_part(part.into());
        let expected = expression.evaluate(&engine, &mut scope).unwrap();
        assert_eq!(
            format!("{expected:?}"),
            format!("{:?}", closed_next(&scope, &borg).unwrap())
        );
    }
}

fn tick_value(name: &str) -> Option<Evaluate> {
    Some(match name {
        "burst_call" => |s, _| {
            let u = s.unit();
            let call = s.input().burst_pressed
                && u.burst.is_ready
                && !matches!(u.body.stance.as_str(), "hurt" | "down");
            Some(Dynamic::from_int(if call { 6 } else { u.burst.call.into() }))
        },
        "memory.calls_special" => |s, _| {
            Some((s.input().special_pressed && !listed(s, "unusable", "special")? && !upper(s.unit())).into())
        },
        "memory.releases_special" => |s, _| {
            if s.unit().partner.is_some() {
                return None;
            }
            Some(flag(s, "has_special")?.into())
        },
        "memory.jump_rest" => |s, _| {
            Some(
                (number(s, "jump_rest")? - s.unit().elapsed_ticks as f32)
                    .max(0.0)
                    .into(),
            )
        },
        "memory.power" => |s, _| {
            let power = number(s, "power")?;
            Some(
                if difference(power, 1.0).abs() <= f32::EPSILON && attacking(s.unit()) {
                    1.0
                } else {
                    (power - 1.0).max(0.0)
                }
                .into(),
            )
        },
        "memory.lacked_blades" => |s, _| Some(flag(s, "lacks_blades")?.into()),
        "memory.shone" => |s, _| Some(flag(s, "shines")?.into()),
        "memory.was_charged" => |s, _| Some(flag(s, "is_charged")?.into()),
        "memory.meets_edge" => |s, _| Some((flag(s, "is_at_edge")? && counter(s, "edge_wait")? == 0).into()),
        "memory.step_is_straight" => |s, b| {
            let u = s.unit();
            let ahead = number(s, "step_turn")?.abs() <= f32::EPSILON && u.known_target().is_some();
            Some(
                (flag(s, "step_is_straight")?
                    || ahead
                        && difference(
                            b.movement.dash.circling.near_distance,
                            u.way_from_start().xz().length() / u.size,
                        ) > f32::EPSILON)
                    .into(),
            )
        },
        "memory.step_heading" => |s, _| {
            let way = s.memory().get("step_way")?.as_array_ref().ok()?;
            let side = way.first()?.as_float().ok()?;
            let view = s.input().view.degrees();
            Some(
                if flag(s, "step_is_straight")? {
                    number(s, "step_heading")?
                } else if side.abs() <= f32::EPSILON {
                    view + number(s, "step_turn")?
                } else {
                    view + side * number(s, "step_bend")?
                }
                .into(),
            )
        },
        "memory.step_is_held" => |s, _| {
            let way = s.memory().get("step_way")?.as_array_ref().ok()?;
            let side = way.first()?.as_float().ok()?;
            Some(
                if side.abs() > f32::EPSILON {
                    difference(s.input().side, side).abs() <= f32::EPSILON
                } else {
                    difference(s.input().ahead, way.get(1)?.as_float().ok()?).abs() <= f32::EPSILON
                }
                .into(),
            )
        },
        "memory.step_facing" => |s, b| {
            let u = s.unit();
            // Repeated braking can leave a positive speed below Rhai's
            // tolerance for zero. Such a unit still holds its facing.
            if difference(0., u.speed) > -f32::EPSILON {
                return Some(u.facing.degrees().into());
            }
            let lead = number(s, "step_lead")?;
            let target = if !b.movement.dash.faces_ahead {
                number(s, "step_heading")? - lead
            } else if difference(lead, 180.).abs() <= f32::EPSILON {
                s.input().view.degrees()
            } else {
                return Some(s.input().view.degrees().into());
            };
            // Match turn()'s conversion of both script arguments to headings.
            let facing = Heading::from_degrees(u.facing.degrees());
            let turn = facing.turn_to(Heading::from_degrees(target));
            Some(facing.turned(turn * 0.2).degrees().into())
        },
        "heading" => |s, _| {
            let u = s.unit();
            let heading = if flag(s, "is_at_edge")? {
                u.rebound?
            } else {
                u.heading
            };
            Some(heading.degrees().into())
        },
        "joint_sizes" => |s, b| {
            (s.unit().joint_sizes.is_empty() && !b.extra.contains_key("blades"))
                .then(|| Dynamic::from_map(Map::new()))
        },
        "interruption" => |s, _| {
            Some(if flag(s, "finds_balance")? {
                "fall".into()
            } else if flag(s, "is_thrown_again")? {
                "knockdown".into()
            } else {
                s.unit().interruption.clone().unwrap_or_default().into()
            })
        },
        "sound" => |s, _| (!flag(s, "meets_edge")?).then_some(Dynamic::UNIT),
        "rumble" => |s, _| (!s.unit().explodes).then_some(Dynamic::UNIT),
        "glow" => |s, _| {
            Some(if s.unit().explodes {
                "hit".into()
            } else if s.unit().is_bursting && !flag(s, "was_bursting")? {
                "burst".into()
            } else {
                Dynamic::UNIT
            })
        },
        "next_glow" => |s, _| {
            Some(if s.unit().is_defeated {
                "defeated".into()
            } else {
                Dynamic::UNIT
            })
        },
        "back_glow" => |s, _| {
            Some(match (flag(s, "is_charged")?, flag(s, "was_charged")?) {
                (true, false) => "charged".into(),
                (false, true) => "charge_end".into(),
                _ => Dynamic::UNIT,
            })
        },
        "waist_turn" => |s, _| Some((s.unit().waist.yaw * number(s, "waist_return")?).into()),
        "waist_pitch" => |s, _| Some((-s.unit().waist.pitch * number(s, "waist_return")?).into()),
        "is_mirrored" => |s, _| {
            let u = s.unit();
            Some(
                if flag(s, "has_sides")? && !matches!(u.body.stance.as_str(), "hurt" | "down") {
                    u.fights_mirrored
                } else {
                    u.layer().animation.is_mirrored
                }
                .into(),
            )
        },
        "gauge" => |s, b| {
            Some(
                if flag(s, "is_freed")? {
                    b.movement.gauge.maximum as f32
                } else {
                    s.unit().gauge
                }
                .into(),
            )
        },
        "memory.gauge_rest" => |s, _| {
            Some(
                if flag(s, "is_freed")? {
                    0
                } else {
                    counter(s, "gauge_rest")?
                }
                .into(),
            )
        },
        "freeze_ticks" => |s, _| {
            Some(
                if s.unit().explodes {
                    16
                } else if flag(s, "meets_edge")? {
                    6
                } else {
                    s.unit().freeze_ticks
                }
                .into(),
            )
        },
        "explodes" => |s, _| {
            Some(
                (s.unit().is_defeated
                    && !flag(s, "has_exploded")?
                    && (counter(s, "defeat_ticks")? >= counter(s, "defeat_delay")?
                        || s.unit().body.stance == "down"))
                    .into(),
            )
        },
        "memory.charges" => weapon_charges,
        "memory.closed" => |s, _| s.memory().get("closed_next").cloned(),
        "memory.closed_next" => closed_next,
        "memory.unusable" => |s, b| {
            if b.extra.contains_key("answers_to") {
                return None;
            }
            let mut buttons = s.memory().get("closed")?.as_array_ref().ok()?.clone();
            buttons.extend(
                b.weapons
                    .iter()
                    .filter(|(_, w)| !w.is_usable)
                    .map(|(name, _)| Dynamic::from(name.clone())),
            );
            Some(Dynamic::from_array(buttons))
        },
        "memory.is_charged" => |s, _| Some(charging(s, "is_full")?.into()),
        "memory.releases_shot" => |s, _| released(s, "shot"),
        "memory.has_special" => |s, _| released(s, "special"),
        "held_sound" => |s, b| {
            let mut held = Array::new();
            if charging(s, "is_gathering")? {
                held.push("charge".into());
            }
            if let Some(name) = &b.sounds.power
                && number(s, "power")? > f32::EPSILON
            {
                held.push(name.clone().into());
            }
            Some(Dynamic::from_array(held))
        },
        "effect_frames" => |s, _| {
            let mut frames = Map::new();
            let charges = s.memory().get("charges")?.as_map_ref().ok()?;
            for (name, charge) in charges.iter() {
                let ticks = charge.as_map_ref().ok()?.get("full_ticks")?.as_int().ok()?;
                let frame = if ticks > 0 {
                    1.1 + 0.1 * ((ticks - 1) % 50) as f32
                } else {
                    0.0
                };
                frames.insert(format!("{name}_charge").into(), Dynamic::from_float(frame));
            }
            Some(Dynamic::from_map(frames))
        },
        "effect" => |s, _| {
            let mut shown = Array::new();
            let shines = flag(s, "shines")?;
            if shines {
                shown.push("power_glints".into());
            }
            if shines != flag(s, "shone")? && !s.unit().is_bursting {
                shown.push("power_flash".into());
            }
            if flag(s, "meets_edge")? {
                shown.extend([Dynamic::from("edge_hit"), Dynamic::from("edge_side")]);
            }
            let charges = s.memory().get("charges")?.as_map_ref().ok()?;
            for (name, charge) in charges.iter() {
                if charge.as_map_ref().ok()?.get("is_gathering")?.as_bool().ok()? {
                    shown.push(format!("{name}_charge").into());
                }
            }
            Some(Dynamic::from_array(shown))
        },
        "memory.is_behind_target" => |s, b| {
            let u = s.unit();
            let target = Heading::of(u.way_from_feet().xz()).in_steps();
            let turn =
                Heading::from_degrees(u.facing.degrees()).turn_to(Heading::from_degrees(target.degrees()));
            let [low, high] = b.aim.sight.unwrap_or([-101.25, 101.25]);
            Some(
                (u.known_target().is_some()
                    && (difference(low, turn) > f32::EPSILON || difference(turn, high) > f32::EPSILON))
                    .into(),
            )
        },
        "memory.is_in_throw" => |s, _| {
            let u = s.unit();
            let role = u.layer().role.as_str();
            Some(
                (u.health > f32::EPSILON
                    && (matches!(role, "knockdown" | "tumble" | "slip")
                        || role == "downed" && u.layer().ticks == 0
                        || role == "iced" && flag(s, "falls_in_ice")?))
                .into(),
            )
        },
        "memory.is_thrown_again" => |s, _| Some((s.unit().is_wedged && flag(s, "is_in_throw")?).into()),
        "memory.throw_ticks" => |s, _| {
            Some(
                counter(s, "throw_ticks")?
                    .checked_sub(INT::from(flag(s, "is_in_throw")?))?
                    .into(),
            )
        },
        "memory.finds_balance" => |s, _| (!flag(s, "is_in_throw")?).then_some(Dynamic::FALSE),
        "memory.is_freed" => |s, _| {
            Some(((s.unit().is_wedged && !flag(s, "is_thrown_again")?) || flag(s, "finds_balance")?).into())
        },
        "memory.changes_side" => |_, b| (!b.extra.contains_key("changes_side")).then_some(Dynamic::FALSE),
        "memory.lacks_blades" => |_, b| (!b.extra.contains_key("blades")).then_some(Dynamic::FALSE),
        "memory.waist_return" => |s, _| {
            let u = s.unit();
            Some(Dynamic::from_float(if upper(u) {
                1.0
            } else if attacking(u) {
                0.5
            } else {
                0.9
            }))
        },
        "memory.step_bend" => |s, b| {
            let u = s.unit();
            let c = &b.movement.dash.circling;
            let distance = u.way_from_start().xz().length() / u.size;
            let angle = if u.known_target().is_none() || difference(distance, c.far_distance) > -f32::EPSILON
            {
                c.far_angle
            } else if difference(distance, c.near_distance) > -f32::EPSILON {
                c.angle
            } else {
                c.angle - 5.0
            };
            Some((90.0 - angle).into())
        },
        "air_jumps" => |s, _| Some(if s.unit().grounded { 0 } else { s.unit().air_jumps }.into()),
        "safe_ticks" => |s, _| {
            let u = s.unit();
            let reset = flag(s, "finds_balance")?
                || u.safe_ticks > 0 && matches!(u.body.stance.as_str(), "hurt" | "down");
            Some(Dynamic::from_int(if reset { 60 } else { u.safe_ticks.into() }))
        },
        "roll" => |s, _| Some((s.unit().roll * 0.9).into()),
        "memory.shines" => |s, _| {
            let u = s.unit();
            u.partner
                .is_none()
                .then(|| (!u.is_defeated && u.is_bursting).into())
        },
        "memory.was_bursting" => |s, _| Some(s.unit().is_bursting.into()),
        "memory.ready_ticks" => |s, _| {
            let ready = if s.unit().partner.is_some() && flag(s, "has_special")? {
                6
            } else {
                counter(s, "ready_ticks")?.checked_sub(1)?.max(0)
            };
            Some(ready.into())
        },
        "memory.defeat_ticks" => |s, _| {
            Some(
                if s.unit().is_defeated {
                    counter(s, "defeat_ticks")?.checked_add(1)?
                } else {
                    0
                }
                .into(),
            )
        },
        "memory.is_at_edge" => |s, _| {
            Some(
                (s.unit().rebound.is_some()
                    && matches!(s.unit().layer().role.as_str(), "knockdown" | "tumble" | "slip"))
                .into(),
            )
        },
        "memory.edge_wait" => |s, _| {
            Some(
                if flag(s, "meets_edge")? {
                    8
                } else {
                    counter(s, "edge_wait")?.checked_sub(1)?.max(0)
                }
                .into(),
            )
        },
        "memory.has_exploded" => |s, _| Some((flag(s, "has_exploded")? || s.unit().explodes).into()),
        "fire" => |_, b| (!b.extra.contains_key("gathers")).then(|| Dynamic::from_array(Vec::new())),
        "is_gone" => |s, _| Some((s.unit().is_gone || flag(s, "has_exploded")?).into()),
        "is_ready" => |s, _| Some((counter(s, "ready_ticks")? > 0).into()),
        _ => return None,
    })
}

fn follow_value(name: &str) -> Option<Evaluate> {
    Some(match name {
        "memory.is_near" => |s, b| {
            let shoots = b.actions.contains_key("shot")
                && !(listed(s, "closed", "shot")? && b.actions.contains_key("near"));
            Some(
                (flag(s, "lets_strike")?
                    && !listed(s, "unusable", "near")?
                    && (!shoots || flag(s, "is_in_range")?))
                .into(),
            )
        },
        "memory.can_shoot" => |s, _| {
            Some((counter(s, "recovery")? == 0 && !upper(s.unit()) && !listed(s, "closed", "shot")?).into())
        },
        "memory.last_clip" => |s, _| {
            let layer = s.unit().layer();
            let name = layer
                .sequence
                .name
                .as_ref()
                .filter(|v| !v.is_empty())
                .cloned()
                .or_else(|| layer.animation.current().map(|clip| clip.clip.clone()));
            Some(name.unwrap_or_default().into())
        },
        "memory.is_in_range" => |s, _| {
            let u = s.unit();
            let range = if u.body.stance == "boosting" {
                u.ranges.near_in_boost
            } else if flag(s, "is_on_floor")? {
                u.ranges.near
            } else {
                u.ranges.near_in_air
            };
            let reach = if difference(1.0, u.size) > f32::EPSILON {
                u.size
            } else {
                1.0 + 0.25 * (u.size - 1.0)
            };
            let gap = u.way_from_start().length() / u.size;
            Some(
                (u.known_target().is_some() && difference(range * reach, gap * u.size) > -f32::EPSILON)
                    .into(),
            )
        },
        "memory.is_on_floor" => |s, b| {
            let u = s.unit();
            let leaves = b
                .plans
                .get(u.layer().role.as_str())
                .is_some_and(|p| p.leaves_floor);
            Some((u.grounded && u.body.stance != "airborne" && !leaves).into())
        },
        "memory.lets_strike" => |s, _| {
            let u = s.unit();
            let role = if upper(u) {
                u.upper.as_ref()?.role.as_str()
            } else {
                u.layer().role.as_str()
            };
            Some(
                (!(upper(u) || u.body.stance == "shooting")
                    || role.starts_with("shot") && !role.starts_with("shot_charged"))
                .into(),
            )
        },
        "memory.can_strike_anew" => |s, b| {
            Some(
                (b.extra.contains_key("near_starts_anew")
                    && flag(s, "started_afar")?
                    && flag(s, "is_in_range")?)
                .into(),
            )
        },
        "memory.waits_for_boost" => {
            |s, _| (s.unit().layer().role != "boost_start").then(|| Dynamic::from_array(Vec::new()))
        }
        "memory.stance" => |s, _| Some(s.unit().body.stance.clone().into()),
        "memory.attack_stance" => |s, _| {
            Some(if attacking(s.unit()) {
                s.memory().get("attack_stance")?.clone()
            } else {
                s.unit().body.stance.clone().into()
            })
        },
        "memory.loses_ground" => |s, _| Some((!s.unit().flies && s.unit().floor_gap > f32::EPSILON).into()),
        "memory.last_action" => |s, _| Some(s.unit().layer().action.clone().into()),
        "memory.recovery" => |s, _| {
            let u = s.unit();
            let ticks = counter(s, "recovery")?;
            let value = if attacking(u) {
                if u.layer().ticks <= 1 { 0 } else { ticks }
            } else if upper(u) {
                ticks
            } else {
                ticks.checked_sub(1)?.max(0)
            };
            Some(value.into())
        },
        "memory.can_attack" => |s, _| Some((counter(s, "recovery")? == 0).into()),
        "memory.can_use_special" => |s, b| {
            Some(
                (counter(s, "recovery")? == 0
                    || s.unit().body.stance == "landing"
                        && b.weapons.get("special").is_some_and(|w| w.cuts_landing))
                .into(),
            )
        },
        "memory.has_struck" => {
            |s, _| Some((flag(s, "has_struck")? && s.unit().body.stance == "striking").into())
        }
        "memory.ticks_at_rest" => |s, _| {
            let u = s.unit();
            Some(
                if upper(u) || matches!(u.body.stance.as_str(), "striking" | "shooting") {
                    0
                } else {
                    counter(s, "ticks_at_rest")?.checked_add(1)?
                }
                .into(),
            )
        },
        "memory.has_shot" => |s, _| Some((flag(s, "has_shot")? && counter(s, "ticks_at_rest")? <= 1).into()),
        "torso_turn" => |s, b| {
            let u = s.unit();
            if upper(u) || attacking(u) {
                Some(u.torso_turn.into())
            } else {
                (!b.extra.contains_key("torso_kept")).then_some(Dynamic::from_float(0.0))
            }
        },
        "pitch" => |s, _| Some((s.unit().pitch * if attacking(s.unit()) { 1.0 } else { 0.9 }).into()),
        "tilt" => |s, _| Some((s.unit().tilt * if attacking(s.unit()) { 1.0 } else { 0.9 }).into()),
        _ => return None,
    })
}

fn time_value(name: &str) -> Option<Evaluate> {
    Some(match name {
        "clip_tempo" => |s, _| {
            s.memory()
                .get("size_level")?
                .as_map_ref()
                .ok()?
                .get("tempo")
                .cloned()
        },
        "stride" => |s, _| {
            s.memory()
                .get("size_level")?
                .as_map_ref()
                .ok()?
                .get("stride")
                .cloned()
        },
        "memory.left_guard" => |s, _| {
            let key = if counter(s, "guard_ticks")? == 60 {
                "full_poise"
            } else {
                "left_guard"
            };
            s.memory().get(key).cloned()
        },
        "memory.combo" => |s, _| {
            if flag(s, "recovers")? {
                Some(Dynamic::from_float(0.))
            } else {
                s.memory().get("combo").cloned()
            }
        },
        "memory.combo_hits" => |s, _| {
            if flag(s, "recovers")? {
                Some(Dynamic::from_int(0))
            } else {
                s.memory().get("combo_hits").cloned()
            }
        },
        "memory.gauge_rest" => |s, _| {
            let last = number(s, "last_gauge")?;
            Some(
                if difference(last, s.unit().gauge) > f32::EPSILON {
                    0
                } else {
                    counter(s, "gauge_rest")?.checked_add(INT::from(flag(s, "fills")?))?
                }
                .into(),
            )
        },
        "gauge" => |s, b| {
            let g = &b.movement.gauge;
            let value = s.unit().gauge;
            Some(
                if flag(s, "fills")? && counter(s, "gauge_rest")? > INT::from(g.refill_delay) {
                    (value + g.refill as f32).min(g.maximum as f32)
                } else {
                    value.max(0.0)
                }
                .into(),
            )
        },
        "size" => |s, b| {
            let level = s.memory().get("size_level")?.as_map_ref().ok()?;
            let wanted = b.body.scale * level.get("scale")?.as_float().ok()?;
            let size = s.unit().size;
            Some(
                if difference(wanted, size) > f32::EPSILON {
                    (size + 0.05).min(wanted)
                } else {
                    (size - 0.05).max(wanted)
                }
                .into(),
            )
        },
        "memory.has_reached_size" => |s, b| {
            let size = s.unit().size;
            let level = s.memory().get("size_level")?.as_map_ref().ok()?;
            Some(
                (difference(size, number(s, "old_size")?).abs() > f32::EPSILON
                    && difference(size, b.body.scale * level.get("scale")?.as_float().ok()?).abs()
                        <= f32::EPSILON)
                    .into(),
            )
        },
        "poise" => |s, _| {
            Some(
                if flag(s, "recovers")? || flag(s, "has_reached_size")? {
                    number(s, "full_poise")?
                } else {
                    s.unit().poise
                }
                .into(),
            )
        },
        "tempo" => |s, _| Some(Dynamic::from_float(if s.unit().is_bursting { 1.5 } else { 1.0 })),
        "reload_tempo" => |s, _| Some(Dynamic::from_float(if s.unit().is_bursting { 10.0 } else { 1.0 })),
        "memory.size_level" => |s, b| {
            if s.unit().conditions.contains_key("resized") || b.extra.contains_key("power_size") {
                return None;
            }
            Some(Dynamic::from_map(Map::from(
                ["scale", "stride", "tempo"].map(|k| (k.into(), Dynamic::from_float(1.0))),
            )))
        },
        "memory.old_size" => |s, _| Some(s.unit().size.into()),
        "memory.is_down" => |s, _| {
            Some((s.unit().is_defeated || matches!(s.unit().body.stance.as_str(), "hurt" | "down")).into())
        },
        "memory.full_poise" => |s, b| {
            Some(
                (b.resilience.poise * (1.0 + 0.5 * (s.unit().size - 1.0)))
                    .floor()
                    .into(),
            )
        },
        "memory.keeps_rush" => |s, _| {
            let last = s.memory().get("last_action")?.as_immutable_string_ref().ok()?;
            Some(
                (matches!(
                    last.as_str(),
                    "swoop_start" | "long_swoop_start" | "swoop" | "swoop_end"
                ) || flag(s, "keeps_rush")? && attacking(s.unit()))
                .into(),
            )
        },
        "memory.fills" => |s, b| {
            Some((!flag(s, "keeps_rush")? && (b.movement.gauge.refills_in_air || s.unit().grounded)).into())
        },
        "memory.last_gauge" => |s, _| Some(s.unit().gauge.into()),
        "memory.raises_dust" => |s, b| Some((s.unit().grounded && b.movement.raises_dust).into()),
        "memory.hit_ticks" => |s, _| {
            Some(
                counter(s, "hit_ticks")?
                    .checked_add(INT::from(s.unit().body.stance != "hurt"))?
                    .into(),
            )
        },
        "memory.recovers" => |s, _| Some((counter(s, "hit_ticks")? == 60).into()),
        "memory.was_special" => |s, _| Some((flag(s, "was_special")? && !flag(s, "recovers")?).into()),
        "memory.is_hurt" => |s, _| Some(matches!(s.unit().body.stance.as_str(), "hurt" | "down").into()),
        "memory.guard_ticks" => |s, _| {
            Some(
                counter(s, "guard_ticks")?
                    .checked_add(INT::from(!flag(s, "is_hurt")?))?
                    .into(),
            )
        },
        "is_guardless" => |s, _| {
            Some(((flag(s, "is_hurt")? && !flag(s, "keeps_guard")?) || flag(s, "lowers_guard")?).into())
        },
        "balance" => |s, b| {
            Some(
                if flag(s, "recovers")? {
                    b.resilience.balance
                } else {
                    s.unit().balance
                }
                .into(),
            )
        },
        _ => return None,
    })
}
