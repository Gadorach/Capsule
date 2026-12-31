use std::collections::BTreeSet;

use capsule_script::convert::{number, text, truth, whole_number};
use rhai::{Array, Dynamic, INT, Map};

use crate::script::ScriptField;
use crate::unit::UnitState;

const WEAPON: &str = "a number of a weapon";

/// What it does, and what leads to it.
pub(super) const ACTION_FIELDS: &[ScriptField<UnitState>] = &[
    ScriptField {
        name: "fallen",
        read: |unit| {
            let fallen = unit.fallen.iter().copied();
            fallen.map(Into::into).collect::<Array>().into()
        },
        write: None,
    },
    ScriptField {
        name: "launched",
        read: |unit| {
            let names = unit.launched.iter().cloned();
            names.map(Dynamic::from).collect::<Array>().into()
        },
        write: None,
    },
    ScriptField {
        name: "openings",
        read: |unit| {
            let openings = unit.openings.iter();
            let openings: Map = openings
                .map(|(name, opening)| (name.as_str().into(), opening.share().into()))
                .collect();
            openings.into()
        },
        write: None,
    },
    ScriptField {
        name: "halts",
        read: |unit| Array::from_iter(unit.layer().halted.iter().cloned().map(Dynamic::from)).into(),
        write: Some(|unit, value| {
            let names = value.into_typed_array().map_err(|_| "a list of names")?;
            unit.layer_mut().halted = names;
            Ok(())
        }),
    },
    ScriptField {
        name: "action",
        read: |unit| unit.layer().action.clone().into(),
        write: None,
    },
    ScriptField {
        name: "role",
        read: |unit| unit.layer().role.clone().into(),
        write: None,
    },
    ScriptField {
        name: "stance",
        read: |unit| unit.body.stance.clone().into(),
        write: Some(|unit, value| text(value).map(|value| unit.body.stance = value)),
    },
    ScriptField {
        name: "body_action",
        read: |unit| unit.body.action.clone().into(),
        write: None,
    },
    ScriptField {
        name: "body_mark",
        read: |unit| unit.body.sequence.mark.into(),
        write: None,
    },
    ScriptField {
        name: "body_finished",
        read: |unit| unit.body.sequence.is_finished.into(),
        write: None,
    },
    ScriptField {
        name: "body_aims",
        read: |unit| unit.body.sequence.aims.into(),
        write: None,
    },
    ScriptField {
        name: "upper_action",
        read: |unit| {
            let upper = unit.upper.as_ref().map(|layer| layer.action.clone());
            upper.unwrap_or_default().into()
        },
        write: None,
    },
    ScriptField {
        name: "upper_role",
        read: |unit| {
            let upper = unit.upper.as_ref().map(|layer| layer.role.clone());
            upper.unwrap_or_default().into()
        },
        write: None,
    },
    ScriptField {
        name: "ticks",
        read: |unit| unit.layer().ticks.into(),
        write: None,
    },
    ScriptField {
        name: "drive",
        read: |unit| unit.layer().sequence.drive.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.layer_mut().sequence.drive = value)),
    },
    ScriptField {
        name: "held_drive",
        read: |unit| {
            let drive = unit.layer().held_drive;
            drive.map_or(Dynamic::UNIT, Dynamic::from_float)
        },
        write: None,
    },
    ScriptField {
        name: "equipment",
        read: |unit| INT::from(unit.layer().sequence.equipment).into(),
        write: None,
    },
    ScriptField {
        name: "weapon",
        read: |unit| INT::from(unit.layer().sequence.weapon).into(),
        write: Some(|unit, value| {
            let weapon = whole_number(&value)?;
            unit.layer_mut().sequence.weapon = u32::try_from(weapon).map_err(|_| WEAPON)?;
            Ok(())
        }),
    },
    ScriptField {
        name: "drive_count",
        read: |unit| unit.layer().drive_count.into(),
        write: None,
    },
    ScriptField {
        name: "aims",
        read: |unit| unit.layer().sequence.aims.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.layer_mut().sequence.aims = value)),
    },
    ScriptField {
        name: "tilts",
        read: |unit| unit.layer().sequence.tilts.into(),
        write: None,
    },
    ScriptField {
        name: "reaction_ticks",
        read: |unit| unit.reaction_ticks.into(),
        write: None,
    },
    ScriptField {
        name: "elapsed_ticks",
        read: |unit| unit.elapsed_ticks.into(),
        write: None,
    },
    ScriptField {
        name: "tempo",
        read: |unit| unit.tempo.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.tempo = value.max(0.0))),
    },
    ScriptField {
        name: "opened",
        read: |unit| name_list(&unit.layer().opened),
        write: None,
    },
    ScriptField {
        name: "closed",
        read: |unit| name_list(&unit.layer().closed),
        write: None,
    },
    ScriptField {
        name: "interruption",
        read: |unit| unit.interruption.clone().unwrap_or_default().into(),
        write: Some(|unit, value| {
            text(value).map(|value| unit.interruption = Some(value).filter(|role| !role.is_empty()))
        }),
    },
    ScriptField {
        name: "interruption_form",
        read: |unit| unit.interruption_form.clone().unwrap_or_default().into(),
        write: Some(|unit, value| {
            text(value).map(|value| unit.interruption_form = Some(value).filter(|form| !form.is_empty()))
        }),
    },
    ScriptField {
        name: "interruption_colour",
        read: |unit| unit.interruption_colour.clone().unwrap_or_default().into(),
        write: Some(|unit, value| {
            text(value)
                .map(|value| unit.interruption_colour = Some(value).filter(|colour| !colour.is_empty()))
        }),
    },
];

/// Names as the scripts see them.
fn name_list(names: &BTreeSet<String>) -> Dynamic {
    let names: Array = names.iter().map(|name| name.as_str().into()).collect();
    names.into()
}
