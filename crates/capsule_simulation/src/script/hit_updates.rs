//! A sustained ray can hit on every tick. Reading `unit.hit` in each
//! expression rebuilds the entire nested report, and the damage scripts
//! copy whole tables to read a single multiplier. Borrow the typed values
//! instead, keeping the assignment order and all original field writers.
use super::unit_updates::{counter, difference, flag, number};
use super::{AssignmentList, ScriptEngine, ScriptError, UnitScope, functions::steps_lost};
use capsule_content::definition::{
    RulesDefinition,
    borg::{BorgDefinition, combat::ReactionStyle},
};
use rhai::{Dynamic, INT, Map};

impl AssignmentList {
    pub(crate) fn apply_hit(
        &self,
        engine: &ScriptEngine,
        scope: &mut UnitScope,
        borg: &BorgDefinition,
        rules: &RulesDefinition,
    ) -> Result<(), ScriptError> {
        if !engine.native_hits {
            return self.apply(engine, scope);
        }
        for assignment in &self.0 {
            if let Some(result) = value(assignment.field(), scope, borg, rules) {
                assignment.assign(scope, result)?;
            } else {
                assignment.apply(engine, scope)?;
            }
        }
        Ok(())
    }
}

// Same endpoint behaviour as the script's two `at` overloads.
fn at(row: &[f32], index: usize) -> f32 {
    row.get(index).or_else(|| row.last()).copied().unwrap_or(1.)
}

fn curve(rows: &[Vec<f32>], row: usize, index: usize) -> f32 {
    rows.get(row).map_or(1., |values| at(values, index))
}

fn lost(left: f32, full: f32) -> usize {
    steps_lost(left, full, 32) as usize
}

#[cfg(test)]
#[test]
fn missing_and_short_damage_curves_match_script_lookups() {
    let engine = super::ScriptEngine::new();
    let rows = vec![vec![], vec![0.75_f32, 0.5, 2.]];
    let mut scope = rhai::Scope::new();
    scope.push_dynamic("rows", rhai::serde::to_dynamic(&rows).unwrap());
    for (row, index) in [(0, 0), (1, 0), (1, 1), (1, 31), (2, 4)] {
        let expression = format!("at(rows, {row}, {index})");
        let actual = engine
            .engine
            .eval_with_scope::<f32>(&mut scope, &expression)
            .unwrap();
        assert_eq!(curve(&rows, row, index), actual);
    }
}

fn value(field: &str, s: &UnitScope, borg: &BorgDefinition, rules: &RulesDefinition) -> Option<Dynamic> {
    let u = s.unit();
    if field.starts_with("on_strike.") {
        let given = u.strike.as_ref()?;
        return Some(match field {
            "on_strike.freeze_ticks" if given.is_shot => u.freeze_ticks.into(),
            "on_strike.memory.has_struck" => (flag(s, "has_struck")? || !given.is_shot).into(),
            "on_strike.suffers" if given.strike.earns.is_empty() => Dynamic::from_map(Map::new()),
            "on_strike.regained" if given.is_shot || !borg.extra.contains_key("takes_back") => {
                u.regained.into()
            }
            _ => return None,
        });
    }
    let h = u.hit.as_ref()?;
    let strike = &h.strike;
    let reaction = &strike.reaction;
    let body = &borg.resilience;
    let down = u.body.stance == "down";
    let reads = |name| flag(s, name);
    let combo = || {
        Some(at(
            &rules.combo_resistance,
            usize::try_from(counter(s, "combo_hits")?).unwrap_or_default(),
        ))
    };
    Some(match field {
        "on_touch.withstands" if strike.gives.is_empty() => Dynamic::FALSE,
        "on_touch.memory.received" if strike.gives.is_empty() => Dynamic::from_map(Map::new()),
        "on_touch.hides_spark" if strike.gives.is_empty() => strike.heals.into(),
        "hit_worth.memory.hit_scale" => (1. + 0.5 * (h.scale - 1.)).into(),
        "hit_worth.memory.given" => {
            let g = &h.giver;
            let curves = if g.is_machine {
                &rules.damage.machine
            } else {
                &rules.damage.players
            };
            let health = if difference(g.health, 200.) > f32::EPSILON {
                1.
            } else {
                curve(
                    &curves.attack_health,
                    strike.health_curve,
                    lost(g.health, g.maximum_health.min(200.)),
                )
            };
            let energy = curve(
                &curves.attack_energy,
                strike.energy_curve,
                lost(g.energy, g.full_energy),
            );
            let share = if g.is_bursting { 2. } else { 1. } * if g.is_halved { 0.5 } else { 1. };
            (share * at(&curves.attack_handicap, g.handicap) * health * energy * (1. + g.growth)).into()
        }
        "hit_damage.memory.size" => (1. + 0.5 * (h.taker.scale - 1.)).into(),
        "hit_damage.memory.taken" => {
            let t = &h.taker;
            let curves = if t.is_machine {
                &rules.damage.machine
            } else {
                &rules.damage.players
            };
            let left = (t.health - strike.damage).max(0.);
            let health = if difference(left, 200.) > f32::EPSILON {
                1.
            } else {
                curve(
                    &curves.defence_health,
                    body.health_curve,
                    lost(left, t.maximum_health.min(200.)),
                )
            };
            let energy = curve(
                &curves.defence_energy,
                body.energy_curve,
                lost(t.energy, t.full_energy),
            );
            let share = if t.is_bursting { 0.5 } else { 1. } * if t.is_halved { 0.5 } else { 1. };
            let share = share * if down { 0.5 } else { 1. };
            let combo = if strike.ignores_combo { 1. } else { combo()? };
            (share * curve(&curves.defence_handicap, body.handicap_curve, t.handicap) / number(s, "size")?
                * health
                * energy
                * combo)
                .into()
        }
        "hit_damage.damage" if !strike.heals => {
            if strike.damage <= f32::EPSILON || h.is_harmless {
                return Some(0_f32.into());
            }
            let mut share = if h.is_ally && !strike.is_ruthless {
                0.25
            } else {
                1.
            };
            if strike.is_ruthless && body.withstands.contains("ruthless") {
                share /= 40.;
            }
            (strike.damage
                * number(s, "hit_scale")?
                * number(s, "given")?
                * h.affinity
                * number(s, "taken")?
                * share)
                .floor()
                .max(1.)
                .into()
        }
        "hit_damage.memory.stagger" => ((strike.stagger * number(s, "hit_scale")?).floor()
            * if h.giver.is_bursting { 2. } else { 1. })
        .into(),
        // A shield can take a hit every tick of a sustained beam. Keep
        // guard depletion, hit stop and the guard-break reaction even
        // though the protected unit loses no health.
        "on_guard.memory.is_hurt" => (down || u.body.stance == "hurt").into(),
        "on_guard.memory.is_behind_guard" => (!reads("is_hurt")? || reads("keeps_guard")?).into(),
        "on_guard.freeze_ticks" => if reads("is_behind_guard")? {
            u.freeze_ticks.max(INT::from(strike.freeze_ticks))
        } else {
            u.freeze_ticks
        }
        .into(),
        "on_guard.memory.guard_ticks" => Dynamic::from_int(if reads("is_behind_guard")? {
            0
        } else {
            counter(s, "guard_ticks")?
        }),
        "on_guard.memory.falls" | "on_guard.memory.is_healed" => Dynamic::FALSE,
        "on_guard.memory.new_guard" => {
            let left = number(s, "left_guard")?;
            let keep = !reads("is_behind_guard")?
                || reads("is_hurt")?
                    && difference(number(s, "full_poise")?, number(s, "stagger")?) > f32::EPSILON;
            if keep { left } else { left - number(s, "stagger")? }.into()
        }
        "on_guard.memory.reacts" => (reads("is_behind_guard")?
            && difference(1., number(s, "new_guard")?) > f32::EPSILON
            && !borg.extra.contains_key("holds_guard"))
        .into(),
        "on_guard.memory.left_guard" => {
            let new = number(s, "new_guard")?;
            if difference(1., new) > f32::EPSILON {
                number(s, "full_poise")?
            } else {
                new
            }
            .into()
        }
        "on_guard.memory.keeps_guard" => if reads("reacts")? {
            body.keeps_guard && !reaction.is_forced
        } else {
            reads("keeps_guard")?
        }
        .into(),
        "on_hit.freeze_ticks" => if strike.is_unfelt {
            u.freeze_ticks
        } else {
            u.freeze_ticks.max(INT::from(strike.freeze_ticks))
        }
        .into(),
        "on_hit.health" => if strike.heals {
            (u.health + u.damage).min(u.maximum_health)
        } else if h.is_guarded {
            u.health
        } else {
            (u.health - u.damage).max(0.)
        }
        .into(),
        "on_hit.glow" => {
            if u.health <= f32::EPSILON && h.taker.health > f32::EPSILON {
                "defeated".into()
            } else if !strike.is_unfelt && !h.is_harmless {
                "hit".into()
            } else {
                Dynamic::UNIT
            }
        }
        "on_hit.memory.is_healed" => {
            (strike.heals && !h.is_guarded && !body.withstands.contains("healing")).into()
        }
        "on_hit.memory.left_balance" => if reaction.is_forced {
            u.balance
        } else {
            u.balance - strike.imbalance
        }
        .into(),
        "on_hit.given_burst" => if strike.is_ruthless || strike.is_unfelt {
            0.
        } else {
            (strike.combo * combo()?).floor().max(1.)
        }
        .into(),
        "on_hit.memory.combo_sum" => {
            ((if reads("falls")? { 0. } else { number(s, "combo")? }) + strike.combo).into()
        }
        "on_hit.memory.left_poise" => {
            let stagger = number(s, "stagger")?;
            let keep = reads("withstands")?
                || h.taker.is_bursting
                || u.layer().role == "iced"
                || (down || u.body.stance == "hurt")
                    && difference(number(s, "full_poise")?, stagger) > f32::EPSILON;
            if keep { u.poise } else { u.poise - stagger }.into()
        }
        "on_hit.memory.reacts" => (!strike.heals
            && !h.is_guarded
            && (difference(1., number(s, "left_poise")?) > f32::EPSILON
                || reads("falls")?
                || reaction.knocks_down && reaction.is_forced)
            || reads("is_healed")?
            || u.health <= f32::EPSILON)
            .into(),
        "reaction.rumble" => {
            let kind = if (reads("reacts")? || u.health <= f32::EPSILON) && !reads("is_healed")? {
                match strike.rumble.name() {
                    "light" => 0,
                    "strong" => 2,
                    _ => 1,
                }
            } else {
                0
            };
            Dynamic::from_int(kind)
        }
        "reaction.memory.is_forced" => (reaction.is_forced || reads("falls")?).into(),
        "reaction.safe_ticks" => {
            Dynamic::from_int(if reads("reacts")? && reads("is_forced")? && !strike.heals {
                60
            } else {
                INT::from(u.safe_ticks)
            })
        }
        "reaction.memory.is_across_again" => (reaction.is_special && reads("was_special")?).into(),
        "reaction.memory.is_thrown" => (!reads("is_healed")?
            && !reads("keeps_guard")?
            && (reaction.knocks_down || reads("falls")? || reads("is_across_again")? || !u.grounded || down))
            .into(),
        "reaction.memory.is_special" => {
            (reaction.is_special && !reads("was_special")? && !reads("is_last_throw")?).into()
        }
        "reaction.memory.shows_all" => {
            matches!(body.reaction, ReactionStyle::Full | ReactionStyle::Rolling).into()
        }
        "reaction.memory.is_sideways" => (reads("is_last_throw")?
            || reads("shows_all")?
                && !down
                && !reads("is_special")?
                && (reads("is_across_again")?
                    || !reaction.is_straight && (reaction.is_sideways || reads("falls")?)))
        .into(),
        "reaction.memory.is_low" => (!reads("is_last_throw")?
            && (down
                || reads("shows_all")?
                    && !reads("is_special")?
                    && !reads("is_across_again")?
                    && !reads("falls")?
                    && h.is_low))
            .into(),
        "reaction.memory.push" => Dynamic::from_int(if down && strike.push < 3 {
            4
        } else {
            strike.push.min(15) as INT
        }),
        "reaction.memory.is_pushed_in_air" => {
            (!reaction.knocks_down && !reads("falls")? && !u.grounded && !down && !reads("is_last_throw")?)
                .into()
        }
        _ => return None,
    })
}
