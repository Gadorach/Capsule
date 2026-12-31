use capsule_script::convert::{number, truth, whole_number};
use rhai::serde::{from_dynamic, to_dynamic};
use rhai::{Dynamic, INT, Map};

use crate::script::ScriptField;
use crate::unit::condition_order::{ConditionOrder, names as condition_names};
use crate::unit::{ActiveSwing, HitReport, UnitState};

const EXPOSED: &str = "a list of joints, or nothing";

/// What the hits do to it, and what it withstands.
pub(super) const HIT_FIELDS: &[ScriptField<UnitState>] = &[
    ScriptField {
        name: "covered",
        read: |unit| unit.last_movement.length().into(),
        write: None,
    },
    ScriptField {
        name: "hides_shadow",
        read: |unit| unit.layer().hides_shadow.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.layer_mut().hides_shadow = value)),
    },
    ScriptField {
        name: "is_untouchable",
        read: |unit| unit.layer().is_untouchable.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.layer_mut().is_untouchable = value)),
    },
    ScriptField {
        name: "is_passing",
        read: |unit| unit.layer().is_passing.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.layer_mut().is_passing = value)),
    },
    ScriptField {
        name: "level",
        read: |unit| INT::from(unit.level).into(),
        write: None,
    },
    ScriptField {
        name: "health",
        read: |unit| unit.health.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.health = value)),
    },
    ScriptField {
        name: "maximum_health",
        read: |unit| unit.maximum_health.into(),
        write: None,
    },
    ScriptField {
        name: "poise",
        read: |unit| unit.poise.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.poise = value)),
    },
    ScriptField {
        name: "damage",
        read: |unit| unit.damage.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.damage = value)),
    },
    ScriptField {
        name: "regained",
        read: |unit| unit.regained.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.regained = value)),
    },
    ScriptField {
        name: "balance",
        read: |unit| unit.balance.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.balance = value)),
    },
    ScriptField {
        name: "freeze_ticks",
        read: |unit| unit.freeze_ticks.into(),
        write: Some(|unit, value| whole_number(&value).map(|value| unit.freeze_ticks = value)),
    },
    ScriptField {
        name: "exposed_joints",
        read: |unit| to_dynamic(&unit.exposed_joints).unwrap_or_default(),
        write: Some(|unit, value| {
            unit.exposed_joints = from_dynamic(&value).map_err(|_| EXPOSED)?;
            Ok(())
        }),
    },
    ScriptField {
        name: "is_protected",
        read: |unit| unit.is_protected.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.is_protected = value)),
    },
    ScriptField {
        name: "safe_ticks",
        read: |unit| INT::from(unit.safe_ticks).into(),
        write: Some(|unit, value| {
            whole_number(&value).map(|value| unit.safe_ticks = u32::try_from(value).unwrap_or_default())
        }),
    },
    ScriptField {
        name: "conditions",
        read: |unit| {
            let conditions = unit.conditions.iter();
            let conditions: Map = conditions
                .map(|(name, state)| (name.as_str().into(), state.script_value()))
                .collect();
            conditions.into()
        },
        write: None,
    },
    ScriptField {
        name: "suffers",
        read: |_| Dynamic::UNIT,
        write: Some(|unit, value| ConditionOrder::asked(value).map(|orders| unit.suffered.extend(orders))),
    },
    ScriptField {
        name: "recovers_from",
        read: |_| Dynamic::UNIT,
        write: Some(|unit, value| condition_names(value).map(|names| unit.cured.extend(names))),
    },
    ScriptField {
        name: "withstands",
        read: |unit| unit.withstands.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.withstands = value)),
    },
    ScriptField {
        name: "hides_spark",
        read: |unit| unit.hides_spark.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.hides_spark = value)),
    },
    ScriptField {
        name: "is_guardless",
        read: |unit| unit.is_guardless.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.is_guardless = value)),
    },
    ScriptField {
        name: "hit",
        read: |unit| unit.hit.as_ref().map_or(Dynamic::UNIT, HitReport::script_value),
        write: None,
    },
    ScriptField {
        name: "has_touched",
        read: |unit| {
            let swing = unit.layer().swing.as_ref();
            (unit.has_just_touched_afar || swing.is_some_and(ActiveSwing::has_touched)).into()
        },
        write: None,
    },
    ScriptField {
        name: "has_just_touched",
        read: |unit| {
            let swing = unit.layer().swing.as_ref();
            (unit.has_just_touched_afar || swing.is_some_and(ActiveSwing::has_just_touched)).into()
        },
        write: None,
    },
    ScriptField {
        name: "strike",
        read: |unit| {
            unit.strike
                .as_ref()
                .map_or(Dynamic::UNIT, HitReport::script_value)
        },
        write: None,
    },
];
