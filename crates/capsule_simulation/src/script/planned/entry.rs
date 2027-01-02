//! Read the stock attack's starting stage and gun without making Rhai
//! loop over copies of all the stages and their exit conditions.
use super::*;

#[derive(serde::Deserialize)]
struct Opening {
    enter: Assignments,
}

pub(super) fn reader(name: &str, text: &str) -> Option<Read> {
    static STRIKE: LazyLock<Option<Opening>> = LazyLock::new(|| {
        toml::from_str(include_str!(
            "../../../../../content/definitions/actions/planned_strike.toml"
        ))
        .ok()
    });
    static SHOT: LazyLock<Option<Opening>> = LazyLock::new(|| {
        toml::from_str(include_str!(
            "../../../../../content/definitions/actions/planned_shot.toml"
        ))
        .ok()
    });
    static UPPER: LazyLock<Option<Opening>> = LazyLock::new(|| {
        toml::from_str(include_str!(
            "../../../../../content/definitions/actions/planned_upper_shot.toml"
        ))
        .ok()
    });
    let (source, read) = match name {
        "memory.plan" => (&STRIKE, Read::Plan),
        "memory.stages" => (&STRIKE, Read::Stages),
        "memory.stage_number" => (&STRIKE, Read::Value(first_stage)),
        "memory.stage" => (&STRIKE, Read::InitialStage),
        "memory.course" => (&STRIKE, Read::InitialCourse),
        "memory.torso_share" => (&SHOT, Read::Value(torso_share)),
        "memory.gun" => (&UPPER, Read::Value(gun)),
        _ => return None,
    };
    source
        .as_ref()?
        .enter
        .0
        .iter()
        .any(|(key, expression)| key == name && expression == text)
        .then_some(read)
}

fn first_stage(s: &UnitScope) -> Option<Dynamic> {
    let m = s.memory();
    let plan = m.get("plan")?.as_map_ref().ok()?;
    let first = if s.unit().body.sequence.aims && present(&plan, "when_legs_aim")? {
        plan.get("when_legs_aim")?
    } else if present(m, "shoots_again")? {
        m.get("shoots_again")?
    } else {
        plan.get("first")?
    };
    // An earlier action may specify the destination explicitly.
    if let Some(over) = m.get("over")
        && over.as_immutable_string_ref().ok()?.as_str() == s.unit().layer().role.as_str()
    {
        let exit = m.get("way_out")?.as_map_ref().ok()?;
        let to = exit.get("to")?.as_array_ref().ok()?;
        if let Some(destination) = to.first() {
            return stage_named(m, destination);
        }
    }
    stage_named(m, first)
}

fn stage_named(m: &Map, first: &Dynamic) -> Option<Dynamic> {
    let stages = m.get("stages")?.as_array_ref().ok()?;
    if !first.is_unit() {
        let first = first.as_immutable_string_ref().ok()?;
        // The script overwrites the index on every match.
        for (i, stage) in stages.iter().enumerate().rev() {
            let stage = stage.as_map_ref().ok()?;
            let name = stage.get("name")?;
            if !name.is_unit() && name.as_immutable_string_ref().ok()?.as_str() == first.as_str() {
                return Some(Dynamic::from_int(i as INT));
            }
        }
    }
    Some(Dynamic::from_int(0))
}

fn torso_share(s: &UnitScope) -> Option<Dynamic> {
    let stages = s.memory().get("stages")?.as_array_ref().ok()?;
    for stage in stages.iter() {
        let stage = stage.as_map_ref().ok()?;
        if stage.get("torso_reach")?.as_float().ok()? > f32::EPSILON {
            return Some(1.0_f32.into());
        }
    }
    Some(0.5_f32.into())
}

fn gun(s: &UnitScope) -> Option<Dynamic> {
    let plan = s.memory().get("plan")?.as_map_ref().ok()?;
    let gun = plan.get("gun")?;
    if !gun.is_unit() && !gun.as_immutable_string_ref().ok()?.is_empty() {
        return Some(gun.clone());
    }
    if plan.get("guns")?.as_array_ref().ok()?.is_empty() && present(&plan, "like")? {
        // The stock script binds the entire inherited plan just to iterate
        // its gun names. Borrow that list without copying the attack stages.
        let like = plan.get("like")?.as_immutable_string_ref().ok()?;
        let borg = s.borg_value()?.read_lock::<Map>()?;
        let plans = borg.get("plans")?.as_map_ref().ok()?;
        let parent = plans.get(like.as_str())?.as_map_ref().ok()?;
        return covering_gun(s, &parent);
    }
    covering_gun(s, &plan)
}

fn covering_gun(s: &UnitScope, plan: &Map) -> Option<Dynamic> {
    let guns = plan.get("guns")?.as_array_ref().ok()?;
    for name in guns.iter() {
        let name = name.as_immutable_string_ref().ok()?;
        if !name.is_empty() && s.unit().covering_guns.iter().any(|g| g.as_str() == name.as_str()) {
            return Some(name.clone().into());
        }
    }
    Some("".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::{AssignmentList, AssignmentSubject, ScriptEngine};
    use crate::unit::UnitState;
    use capsule_content::layer::DefinitionKey;

    fn borg(offset: INT) -> Dynamic {
        let plan = |n: INT| {
            Dynamic::from_map(Map::from([
                ("like".into(), Dynamic::UNIT),
                (
                    "stages".into(),
                    Dynamic::from_array(vec![Dynamic::from_int(offset + n)]),
                ),
            ]))
        };
        let plans = Map::from([
            ("shot".into(), plan(1)),
            ("shot_mirrored".into(), plan(2)),
            ("near".into(), plan(3)),
        ]);
        Dynamic::from_map(Map::from([("plans".into(), plans.into())]))
            .into_read_only()
            .into_shared()
    }

    #[test]
    fn repeat_requires_the_same_plan_and_unmodified_copies() {
        let mut engine = ScriptEngine::new();
        engine.native_updates = true;
        let mut s = UnitScope::new(&engine, UnitState::default(), borg(0), Dynamic::UNIT);
        let key = DefinitionKey {
            kind: DefinitionKind::Action,
            id: "planned_strike".parse().unwrap(),
        };
        let source = AssignmentSource {
            definition: &key,
            part: "enter",
            subject: AssignmentSubject::Unit,
        };
        let mut stock: Opening = toml::from_str(include_str!(
            "../../../../../content/definitions/actions/planned_strike.toml"
        ))
        .unwrap();
        stock
            .enter
            .0
            .retain(|(name, _)| matches!(name.as_str(), "memory.plan" | "memory.stages"));
        let list = AssignmentList::compile(&engine, &source, &stock.enter).unwrap();
        assert!(reader("memory.plan", "borg.plans.shot").is_none());
        let check = |s: &mut UnitScope, wanted| {
            list.apply(&engine, s).unwrap();
            assert!(Read::Plan.copy_stage(s, "plan").is_some());
            assert!(Read::Stages.copy_stage(s, "stages").is_some());
            assert_eq!(
                s.memory()["stages"].as_array_ref().unwrap()[0].as_int(),
                Ok(wanted)
            );
        };
        s.unit_mut().body.role = "shot".into();
        check(&mut s, 1);
        check(&mut s, 1);
        s.unit_mut().fights_mirrored = true;
        check(&mut s, 2);
        s.unit_mut().body.role = "near".into();
        check(&mut s, 3);
        s.remember("stages", Dynamic::UNIT);
        assert!(Read::Stages.copy_stage(&mut s, "stages").is_none());
        check(&mut s, 3);
        s.remember("plan", Dynamic::UNIT);
        check(&mut s, 3);
        s.memory_mut().clear();
        check(&mut s, 3);
        s.set_borg(borg(10));
        check(&mut s, 13);
    }

    #[test]
    fn legs_override_a_repeat_and_last_matching_stage_wins() {
        let engine = ScriptEngine::new();
        let mut s = UnitScope::new(&engine, UnitState::default(), Dynamic::UNIT, Dynamic::UNIT);
        s.remember(
            "plan",
            Map::from([
                ("first".into(), "first".into()),
                ("when_legs_aim".into(), "aim".into()),
            ])
            .into(),
        );
        let stages = ["first", "repeat", "aim", "repeat"].map(|name| {
            Dynamic::from_map(Map::from([
                ("name".into(), name.into()),
                ("torso_reach".into(), f32::EPSILON.into()),
            ]))
        });
        s.remember("stages", Dynamic::from_array(stages.into()));
        s.remember("shoots_again", "repeat".into());
        assert_eq!(first_stage(&s).unwrap().as_int(), Ok(3));
        s.unit_mut().body.sequence.aims = true;
        assert_eq!(first_stage(&s).unwrap().as_int(), Ok(2));
        assert_eq!(torso_share(&s).unwrap().as_float(), Ok(0.5));
        s.remember("over", s.unit().body.role.clone().into());
        assert!(first_stage(&s).is_none());
        for (names, expected) in [(vec![], 2), (vec!["repeat", "first"], 3), (vec!["absent"], 0)] {
            let to = Dynamic::from_array(names.into_iter().map(Dynamic::from).collect());
            s.remember("way_out", Map::from([("to".into(), to)]).into());
            assert_eq!(first_stage(&s).unwrap().as_int(), Ok(expected));
        }
    }

    #[test]
    fn gun_selection_uses_local_order_then_the_named_parent() {
        let engine = ScriptEngine::new();
        let mut s = UnitScope::new(&engine, UnitState::default(), Dynamic::UNIT, Dynamic::UNIT);
        s.unit_mut().covering_guns = vec!["right".into(), "left".into()];
        let plan = |gun: Dynamic, guns: rhai::Array| {
            Dynamic::from_map(Map::from([
                ("gun".into(), gun),
                ("guns".into(), Dynamic::from_array(guns)),
                ("like".into(), "shot".into()),
            ]))
        };
        s.remember(
            "plan",
            plan(Dynamic::UNIT, vec!["other".into(), "left".into(), "right".into()]),
        );
        assert_eq!(gun(&s).unwrap().into_string().unwrap(), "left");
        s.remember("plan", plan("other".into(), vec!["right".into()]));
        assert_eq!(gun(&s).unwrap().into_string().unwrap(), "other");
        s.remember("plan", plan(Dynamic::UNIT, vec![]));
        assert!(gun(&s).is_none());
        let parent = plan(Dynamic::UNIT, vec!["other".into(), "right".into(), "left".into()]);
        let plans = Map::from([("shot".into(), parent)]);
        s.set_borg(
            Dynamic::from_map(Map::from([("plans".into(), plans.into())]))
                .into_read_only()
                .into_shared(),
        );
        assert_eq!(gun(&s).unwrap().into_string().unwrap(), "right");
        s.remember("plan", plan(Dynamic::UNIT, vec!["other".into()]));
        assert_eq!(gun(&s).unwrap().into_string().unwrap(), "");
    }
}
