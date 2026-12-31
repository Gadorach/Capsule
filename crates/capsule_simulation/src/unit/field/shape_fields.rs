use std::collections::BTreeMap;

use capsule_script::convert::{number, text, truth};
use rhai::serde::{from_dynamic, to_dynamic};
use rhai::{Array, Dynamic, Map};

use crate::script::ScriptField;
use crate::unit::triple::{list, size, sizes, triple};
use crate::unit::{AmmunitionState, GlowManner, GlowRequest, PartChange, UnitDouble, UnitState};

const GLOW: &str = "the identifier of a colour to add";
const JETS: &str = "a list of numbers of jets";
const JOINTS: &str = "a value for each number of a joint";
const PART_CHANGES: &str = "a change for each name of a part";
const EFFECT_FRAMES: &str = "a moment for each name of an effect";
/// Smallest size a script can give, so that distances can still be compared with it.
const SMALLEST_SIZE: f32 = 0.01;

/// What its body looks like.
pub(super) const SHAPE_FIELDS: &[ScriptField<UnitState>] = &[
    ScriptField {
        name: "form",
        read: |unit| unit.form.clone().into(),
        write: None,
    },
    ScriptField {
        name: "colour",
        read: |unit| unit.colour.clone().into(),
        write: None,
    },
    ScriptField {
        name: "torso_turn",
        read: |unit| unit.torso_turn.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.torso_turn = value)),
    },
    ScriptField {
        name: "waist_turn",
        read: |unit| unit.waist.yaw.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.waist.yaw = value)),
    },
    ScriptField {
        name: "waist_pitch",
        read: |unit| (-unit.waist.pitch).into(),
        write: Some(|unit, value| number(&value).map(|value| unit.waist.pitch = -value)),
    },
    ScriptField {
        name: "covers_legs",
        read: |unit| unit.layer().covers_legs.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.layer_mut().covers_legs = value)),
    },
    ScriptField {
        name: "joint_turns",
        read: |unit| by_joint(&unit.layer().joint_turns, Dynamic::from_float),
        write: Some(|unit, value| {
            of_joints(&value, number).map(|turns| unit.layer_mut().joint_turns = turns)
        }),
    },
    ScriptField {
        name: "joint_sizes",
        read: |unit| by_joint(&unit.joint_sizes, size),
        write: Some(|unit, value| of_joints(&value, sizes).map(|sizes| unit.joint_sizes = sizes)),
    },
    ScriptField {
        name: "joint_angles",
        read: |unit| by_joint(&unit.joint_angles, list),
        write: Some(|unit, value| of_joints(&value, triple).map(|angles| unit.joint_angles = angles)),
    },
    ScriptField {
        name: "joint_shifts",
        read: |unit| by_joint(&unit.joint_shifts, list),
        write: Some(|unit, value| of_joints(&value, triple).map(|shifts| unit.joint_shifts = shifts)),
    },
    ScriptField {
        name: "shown_parts",
        read: |unit| to_dynamic(&unit.shown_parts).unwrap_or_default(),
        write: None,
    },
    ScriptField {
        name: "part_changes",
        read: |unit| {
            let changes = unit.part_changes.iter();
            let changes = changes.map(|(name, change)| (name.as_str().into(), change.to_dynamic()));
            changes.collect::<Map>().into()
        },
        write: Some(|unit, value| part_changes(&value).map(|changes| unit.part_changes = changes)),
    },
    ScriptField {
        name: "double",
        read: |unit| unit.double.map_or(Dynamic::UNIT, UnitDouble::to_dynamic),
        write: Some(|unit, value| UnitDouble::read(&value).map(|double| unit.double = double)),
    },
    ScriptField {
        name: "opacity",
        read: |unit| unit.opacity.map_or(Dynamic::UNIT, Dynamic::from_float),
        write: Some(|unit, value| {
            let opacity = if value.is_unit() {
                None
            } else {
                Some(number(&value)?.clamp(0.0, 1.0))
            };
            unit.opacity = opacity;
            Ok(())
        }),
    },
    ScriptField {
        name: "whirl_turn",
        read: |unit| unit.whirl_turn.map_or(Dynamic::UNIT, Dynamic::from_float),
        write: Some(|unit, value| {
            let is_none = value.is_unit();
            unit.whirl_turn = (!is_none).then(|| number(&value)).transpose()?;
            Ok(())
        }),
    },
    ScriptField {
        name: "effect_frames",
        read: |unit| {
            let frames = unit.effect_frames.iter();
            let frames = frames.map(|(name, frame)| (name.as_str().into(), Dynamic::from_float(*frame)));
            frames.collect::<Map>().into()
        },
        write: Some(|unit, value| effect_frames(&value).map(|frames| unit.effect_frames = frames)),
    },
    ScriptField {
        name: "part_places",
        read: |unit| {
            let places = unit.part_places.iter();
            let places = places.map(|(name, place)| (name.as_str().into(), place.to_dynamic()));
            places.collect::<Map>().into()
        },
        write: None,
    },
    ScriptField {
        name: "is_hidden",
        read: |unit| unit.layer().is_hidden.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.layer_mut().is_hidden = value)),
    },
    ScriptField {
        name: "size",
        read: |unit| unit.size.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.size = value.max(SMALLEST_SIZE))),
    },
    ScriptField {
        name: "missing_parts",
        read: |unit| {
            let missing = unit.missing_parts().map(|name| Dynamic::from(name.to_owned()));
            missing.collect::<rhai::Array>().into()
        },
        write: None,
    },
    ScriptField {
        name: "loses",
        read: |_| Dynamic::UNIT,
        write: Some(|unit, value| text(value).map(|name| unit.lose_part(name.to_string()))),
    },
    ScriptField {
        name: "regains",
        read: |_| Dynamic::UNIT,
        write: Some(|unit, value| text(value).map(|name| unit.regain_part(&name))),
    },
    ScriptField {
        name: "restores",
        read: |_| Dynamic::UNIT,
        write: Some(|unit, value| {
            let name = Some(value)
                .filter(|value| !value.is_unit())
                .map(text)
                .transpose()?;
            let ammunition = name.and_then(|name| unit.ammunition.get_mut(name.as_str()));
            ammunition.into_iter().for_each(AmmunitionState::give_back);
            Ok(())
        }),
    },
    ScriptField {
        name: "glow",
        read: |_| Dynamic::UNIT,
        write: Some(|unit, value| ask_glow(unit, &value, GlowManner::AtOnce)),
    },
    ScriptField {
        name: "next_glow",
        read: |_| Dynamic::UNIT,
        write: Some(|unit, value| ask_glow(unit, &value, GlowManner::Afterwards)),
    },
    ScriptField {
        name: "back_glow",
        read: |_| Dynamic::UNIT,
        write: Some(|unit, value| ask_glow(unit, &value, GlowManner::Behind)),
    },
    ScriptField {
        name: "jets",
        read: |unit| {
            let jets = unit.body.jets.iter().map(|jet| Dynamic::from_int((*jet).into()));
            jets.collect::<Array>().into()
        },
        write: Some(|unit, value| {
            if !value.is_unit() {
                unit.body.wanted_jets = Some(from_dynamic(&value).map_err(|_| JETS)?);
            }
            Ok(())
        }),
    },
];

/// Asks for a colour, unless the script gives nothing.
fn ask_glow(unit: &mut UnitState, value: &Dynamic, manner: GlowManner) -> Result<(), &'static str> {
    if !value.is_unit() {
        let glow = from_dynamic(value).map_err(|_| GLOW)?;
        unit.glows.push(GlowRequest { glow, manner });
    }
    Ok(())
}

/// A number for each joint, as the scripts see them.
fn part_changes(value: &Dynamic) -> Result<BTreeMap<String, PartChange>, &'static str> {
    let changes = value.as_map_ref().map_err(|_| PART_CHANGES)?;
    let changes = changes.iter();
    changes
        .map(|(name, change)| Ok((name.to_string(), PartChange::read(change)?)))
        .collect()
}

fn effect_frames(value: &Dynamic) -> Result<BTreeMap<String, f32>, &'static str> {
    let frames = value.as_map_ref().map_err(|_| EFFECT_FRAMES)?;
    let frames = frames.iter();
    frames
        .map(|(name, frame)| Ok((name.to_string(), number(frame)?)))
        .collect()
}

fn by_joint<Value: Copy>(values: &BTreeMap<usize, Value>, shown: fn(Value) -> Dynamic) -> Dynamic {
    let values: Map = values
        .iter()
        .map(|(joint, &value)| (joint.to_string().into(), shown(value)))
        .collect();
    values.into()
}

/// What a script gives each joint.
fn of_joints<Value>(
    value: &Dynamic,
    read: fn(&Dynamic) -> Result<Value, &'static str>,
) -> Result<BTreeMap<usize, Value>, &'static str> {
    let values = value.as_map_ref().map_err(|_| JOINTS)?;
    let values = values.iter().map(|(joint, value)| {
        let joint = joint.parse().map_err(|_| JOINTS)?;
        Ok((joint, read(value)?))
    });
    values.collect()
}
