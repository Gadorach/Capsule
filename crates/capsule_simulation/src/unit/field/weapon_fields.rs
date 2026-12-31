use capsule_content::definition::borg::combat::AmmunitionDefinition;
use capsule_script::convert::{number, text, truth};
use rhai::serde::{from_dynamic, to_dynamic};
use rhai::{Array, Dynamic, ImmutableString, Map};

use crate::script::ScriptField;
use crate::unit::{AmmunitionState, ShotOrder, UnitState};

const RANGES: &str = "the distance of each way to attack";

/// What it holds, shoots and spends.
pub(super) const WEAPON_FIELDS: &[ScriptField<UnitState>] = &[
    ScriptField {
        name: "fights_mirrored",
        read: |unit| unit.fights_mirrored.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.fights_mirrored = value)),
    },
    ScriptField {
        name: "ranges",
        read: |unit| to_dynamic(unit.ranges).unwrap_or_default(),
        write: Some(|unit, value| {
            unit.ranges = from_dynamic(&value).map_err(|_| RANGES)?;
            Ok(())
        }),
    },
    ScriptField {
        name: "is_aimless",
        read: |unit| unit.is_aimless.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.is_aimless = value)),
    },
    ScriptField {
        name: "reload_tempo",
        read: |unit| unit.reload_tempo.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.reload_tempo = value.max(0.0))),
    },
    ScriptField {
        name: "gun",
        read: |unit| unit.layer().gun.name.clone().into(),
        write: Some(|unit, value| text(value).map(|value| unit.layer_mut().gun.name = value)),
    },
    ScriptField {
        name: "holds_gun",
        read: |unit| unit.layer().gun.is_held.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.layer_mut().gun.is_held = value)),
    },
    ScriptField {
        name: "has_aimed_gun",
        read: |unit| unit.layer().gun.is_aimed.into(),
        write: None,
    },
    ScriptField {
        name: "nearest_gun",
        read: |unit| unit.nearest_gun.clone().into(),
        write: None,
    },
    ScriptField {
        name: "covering_guns",
        read: |unit| Array::from_iter(unit.covering_guns.iter().cloned().map(Dynamic::from)).into(),
        write: None,
    },
    ScriptField {
        name: "empty_ammunition",
        read: |unit| {
            let name = unit.empty_ammunition.clone();
            name.map_or(Dynamic::UNIT, Into::into)
        },
        write: None,
    },
    ScriptField {
        name: "ammunition",
        read: |unit| {
            let shots = unit.ammunition.iter();
            let shots: Map = shots
                .map(|(name, state)| (name.into(), Dynamic::from_int(state.count.into())))
                .collect();
            shots.into()
        },
        write: None,
    },
    ScriptField {
        name: "supplies",
        read: |unit| {
            let supplies = unit.ammunition.iter();
            let supplies = supplies.map(|(name, state)| (name.into(), supply(state)));
            supplies.collect::<Map>().into()
        },
        write: None,
    },
    ScriptField {
        name: "reloads",
        read: |unit| {
            let shots = unit.ammunition.iter();
            let shots: Map = shots
                .map(|(name, state)| (name.into(), Dynamic::from_float(state.reload_ticks)))
                .collect();
            shots.into()
        },
        write: None,
    },
    ScriptField {
        name: "missed_ammunition",
        read: |unit| {
            let missed = unit.missed_ammunition.first().cloned();
            missed.map_or(Dynamic::UNIT, Dynamic::from)
        },
        write: Some(|unit, value| {
            if !value.is_unit() {
                unit.missed_ammunition.insert(text(value)?);
            }
            Ok(())
        }),
    },
    ScriptField {
        name: "fire",
        read: |unit| {
            unit.shots
                .last()
                .map(|order| order.name.clone())
                .unwrap_or_default()
                .into()
        },
        write: Some(|unit, value| ShotOrder::asked(value).map(|orders| unit.shots.extend(orders))),
    },
    ScriptField {
        name: "held",
        read: |unit| {
            unit.held
                .iter()
                .cloned()
                .map(Dynamic::from)
                .collect::<Array>()
                .into()
        },
        write: None,
    },
    ScriptField {
        name: "holds",
        read: |_| ImmutableString::new().into(),
        write: Some(|unit, value| {
            text(value).map(|name| {
                unit.held.insert(name);
            })
        }),
    },
    ScriptField {
        name: "releases",
        read: |_| ImmutableString::new().into(),
        write: Some(|unit, value| {
            text(value).map(|name| {
                unit.held.remove(&name);
            })
        }),
    },
    ScriptField {
        name: "regain",
        read: |_| ImmutableString::new().into(),
        write: Some(|unit, value| {
            text(value).map(|name| {
                unit.regain_shot(&name);
            })
        }),
    },
    ScriptField {
        name: "spend",
        read: |_| ImmutableString::new().into(),
        write: Some(|unit, value| {
            text(value).map(|name| {
                unit.spend(&name);
            })
        }),
    },
    ScriptField {
        name: "lets_go",
        read: |unit| unit.lets_go.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.lets_go = value)),
    },
    ScriptField {
        name: "calls",
        read: |_| Dynamic::UNIT,
        write: Some(|unit, value| {
            if !value.is_unit() {
                unit.calls.push(text(value)?);
            }
            Ok(())
        }),
    },
];

/// What an ammunition is for a unit, as the scripts see it.
fn supply(state: &AmmunitionState) -> Dynamic {
    let AmmunitionDefinition {
        maximum,
        reload_ticks,
        ..
    } = state.definition;
    let supply = [("maximum", maximum), ("reload_ticks", reload_ticks)];
    let supply = supply.map(|(name, value)| (name.into(), Dynamic::from_int(value.into())));
    supply.into_iter().collect::<Map>().into()
}
