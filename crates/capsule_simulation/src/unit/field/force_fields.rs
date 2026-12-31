use capsule_script::convert::{number, truth, whole_number};
use rhai::{Dynamic, INT};

use crate::script::ScriptField;
use crate::unit::{PartnerState, UnitState};

/// Its place among the others of its force.
pub(super) const FORCE_FIELDS: &[ScriptField<UnitState>] = &[
    ScriptField {
        name: "team",
        read: |unit| INT::try_from(unit.team).unwrap_or(INT::MAX).into(),
        write: None,
    },
    ScriptField {
        name: "is_first",
        read: |unit| unit.is_first.into(),
        write: None,
    },
    ScriptField {
        name: "is_bursting",
        read: |unit| unit.is_bursting.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.is_bursting = value)),
    },
    ScriptField {
        name: "burst",
        read: |unit| unit.burst.script_value(),
        write: None,
    },
    ScriptField {
        name: "burst_call",
        read: |unit| INT::from(unit.burst.call).into(),
        write: Some(|unit, value| {
            whole_number(&value).map(|value| unit.burst.call = u32::try_from(value).unwrap_or_default())
        }),
    },
    ScriptField {
        name: "partner",
        read: |unit| {
            unit.partner
                .as_ref()
                .map_or(Dynamic::UNIT, PartnerState::script_value)
        },
        write: None,
    },
    ScriptField {
        name: "fusion_step",
        read: |unit| unit.fusion_step.into(),
        write: Some(|unit, value| whole_number(&value).map(|value| unit.fusion_step = value)),
    },
    ScriptField {
        name: "fuses",
        read: |unit| unit.fuses.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.fuses = value)),
    },
    ScriptField {
        name: "is_carried",
        read: |unit| unit.is_carried.into(),
        write: None,
    },
    ScriptField {
        name: "is_ready",
        read: |unit| unit.is_ready.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.is_ready = value)),
    },
    ScriptField {
        name: "given_burst",
        read: |unit| unit.burst.given.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.burst.given = value)),
    },
    ScriptField {
        name: "is_defeated",
        read: |unit| unit.is_defeated.into(),
        write: None,
    },
    ScriptField {
        name: "is_led",
        read: |unit| unit.is_led.into(),
        write: None,
    },
    ScriptField {
        name: "has_won",
        read: |unit| unit.has_won.into(),
        write: None,
    },
    ScriptField {
        name: "explodes",
        read: |unit| unit.explodes.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.explodes = value)),
    },
    ScriptField {
        name: "has_reserve",
        read: |unit| unit.has_reserve.into(),
        write: None,
    },
    ScriptField {
        name: "leaves",
        read: |unit| unit.leaves.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.leaves = value)),
    },
    ScriptField {
        name: "is_gone",
        read: |unit| unit.is_gone.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.is_gone = value)),
    },
    ScriptField {
        name: "chance",
        read: |unit| unit.chance.into(),
        write: None,
    },
];
