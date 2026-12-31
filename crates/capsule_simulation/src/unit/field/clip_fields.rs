use capsule_script::convert::{number, text, truth, whole_number};
use rhai::{Array, Dynamic, INT, Map};

use crate::script::ScriptField;
use crate::unit::{LimbRequest, UnitState};

/// The clips and the sequences it plays.
pub(super) const CLIP_FIELDS: &[ScriptField<UnitState>] = &[
    ScriptField {
        name: "clip",
        read: |unit| {
            let clip = unit.layer().animation.current().map(|moment| moment.clip.clone());
            clip.unwrap_or_default().into()
        },
        write: Some(|unit, value| text(value).map(|value| unit.layer_mut().wanted_clip = Some(value))),
    },
    ScriptField {
        name: "step_clip",
        read: |unit| unit.layer().wanted_step_clip.clone().unwrap_or_default().into(),
        write: Some(|unit, value| {
            text(value)
                .map(|name| unit.layer_mut().wanted_step_clip = Some(name).filter(|name| !name.is_empty()))
        }),
    },
    ScriptField {
        name: "is_mirrored",
        read: |unit| unit.layer().animation.is_mirrored.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.layer_mut().animation.is_mirrored = value)),
    },
    ScriptField {
        name: "legs_clip",
        read: |unit| {
            let legs = unit.layer().legs.as_ref();
            let clip = legs
                .and_then(|legs| legs.animation.current())
                .map(|moment| moment.clip.clone());
            clip.unwrap_or_default().into()
        },
        write: Some(|unit, value| {
            LimbRequest::read(&value).map(|request| unit.layer_mut().wanted_legs = Some(request))
        }),
    },
    ScriptField {
        name: "wings_clip",
        read: |unit| {
            let wings = unit.layer().wings.as_ref();
            let clip = wings
                .and_then(|wings| wings.animation.current())
                .map(|moment| moment.clip.clone());
            clip.unwrap_or_default().into()
        },
        write: Some(|unit, value| {
            LimbRequest::read(&value).map(|request| unit.layer_mut().wanted_wings = Some(request))
        }),
    },
    ScriptField {
        name: "sequence",
        read: |unit| unit.layer().sequence.name.clone().unwrap_or_default().into(),
        write: Some(|unit, value| text(value).map(|value| unit.layer_mut().wanted_sequence = Some(value))),
    },
    ScriptField {
        name: "goes_on",
        read: |unit| unit.layer().wants_next_step.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.layer_mut().wants_next_step = value)),
    },
    ScriptField {
        name: "is_paused",
        read: |unit| unit.layer().is_paused.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.layer_mut().is_paused = value)),
    },
    ScriptField {
        name: "start_frame",
        read: |unit| unit.layer().wanted_frame.unwrap_or_default().into(),
        write: Some(|unit, value| {
            number(&value)
                .map(|value| unit.layer_mut().wanted_frame = Some(value).filter(|frame| *frame >= 0.0))
        }),
    },
    ScriptField {
        name: "blend_ticks",
        read: |unit| {
            let ticks = unit.layer().wanted_blend.unwrap_or_default();
            INT::from(ticks).into()
        },
        write: Some(|unit, value| {
            whole_number(&value).map(|value| unit.layer_mut().wanted_blend = u32::try_from(value).ok())
        }),
    },
    ScriptField {
        name: "waits",
        read: |unit| unit.layer().wanted_wait.map_or(Dynamic::UNIT, Dynamic::from_bool),
        write: Some(|unit, value| {
            let waits = if value.is_unit() {
                None
            } else {
                Some(truth(&value)?)
            };
            unit.layer_mut().wanted_wait = waits;
            Ok(())
        }),
    },
    ScriptField {
        name: "pace",
        read: |unit| unit.layer().pace.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.layer_mut().pace = value)),
    },
    ScriptField {
        name: "blended_pace",
        read: |unit| {
            let pace = unit.layer().blended_pace;
            pace.map_or(Dynamic::UNIT, Dynamic::from_float)
        },
        write: Some(|unit, value| {
            let pace = if value.is_unit() {
                None
            } else {
                Some(number(&value)?)
            };
            unit.layer_mut().blended_pace = pace;
            Ok(())
        }),
    },
    ScriptField {
        name: "plays_at_once",
        read: |unit| unit.layer().plays_at_once.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.layer_mut().plays_at_once = value)),
    },
    ScriptField {
        name: "strides",
        read: |unit| {
            let strides = unit.measured.iter();
            let strides = strides.map(|(joint, measured)| {
                let way = measured.stride.to_array().map(Dynamic::from).to_vec();
                (joint.to_string().into(), Dynamic::from_array(way))
            });
            strides.collect::<Map>().into()
        },
        write: None,
    },
    ScriptField {
        name: "clip_speed",
        read: |unit| unit.clip_speed().into(),
        write: None,
    },
    ScriptField {
        name: "clip_heading",
        read: |unit| unit.clip_heading().degrees().into(),
        write: None,
    },
    ScriptField {
        name: "clip_frame",
        read: |unit| unit.layer().animation.frame().into(),
        write: None,
    },
    ScriptField {
        name: "clip_length",
        read: |unit| unit.layer().animation.length().into(),
        write: None,
    },
    ScriptField {
        name: "moves_with_clip",
        read: |unit| unit.body.animation.moves_unit.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.body.animation.moves_unit = value)),
    },
    ScriptField {
        name: "clip_finished",
        read: |unit| unit.layer().animation.is_finished().into(),
        write: None,
    },
    ScriptField {
        name: "clip_played",
        read: |unit| unit.layer().animation.has_reached_end().into(),
        write: None,
    },
    ScriptField {
        name: "blending",
        read: |unit| unit.layer().animation.is_blending().into(),
        write: None,
    },
    ScriptField {
        name: "blend_left",
        read: |unit| unit.layer().animation.blend_left().into(),
        write: None,
    },
    ScriptField {
        name: "clip_moves_unit",
        read: |unit| unit.layer().animation.moves_unit.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.layer_mut().animation.moves_unit = value)),
    },
    ScriptField {
        name: "clip_looped",
        read: |unit| unit.layer().animation.is_looping.into(),
        write: None,
    },
    ScriptField {
        name: "sequence_finished",
        read: |unit| unit.layer().sequence.is_finished.into(),
        write: None,
    },
    ScriptField {
        name: "sequence_over",
        read: |unit| unit.layer().sequence.is_over.into(),
        write: None,
    },
    ScriptField {
        name: "sequence_repeated",
        read: |unit| unit.layer().sequence.has_repeated.into(),
        write: None,
    },
    ScriptField {
        name: "mark",
        read: |unit| unit.layer().sequence.mark.into(),
        write: Some(|unit, value| whole_number(&value).map(|value| unit.layer_mut().sequence.mark = value)),
    },
    ScriptField {
        name: "link",
        read: |unit| unit.layer().sequence.link.into(),
        write: Some(|unit, value| whole_number(&value).map(|value| unit.layer_mut().sequence.link = value)),
    },
    ScriptField {
        name: "signals",
        read: |unit| {
            let signals = unit.layer().sequence.signals.iter().copied();
            signals.map(Dynamic::from).collect::<Array>().into()
        },
        write: None,
    },
    ScriptField {
        name: "clip_time",
        read: |unit| (unit.clip_tempo * unit.layer().animation.speed()).into(),
        write: None,
    },
    ScriptField {
        name: "clip_tempo",
        read: |unit| unit.clip_tempo.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.clip_tempo = value.max(0.0))),
    },
];
