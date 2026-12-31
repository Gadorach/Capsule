use capsule_script::convert::{text, texts, whole_number};
use rhai::{Dynamic, INT, ImmutableString};

use crate::script::ScriptField;
use crate::unit::{CameraRequest, MusicCall, UnitSound, UnitState};

const PATTERN: &str = "the number of a pattern";

/// What the players hear, feel and see of it.
pub(super) const SENSE_FIELDS: &[ScriptField<UnitState>] = &[
    ScriptField {
        name: "sound",
        read: |_| Dynamic::UNIT,
        write: Some(|unit, value| UnitSound::asked(&value, false).map(|sound| unit.sounds.extend(sound))),
    },
    ScriptField {
        name: "near_sound",
        read: |_| Dynamic::UNIT,
        write: Some(|unit, value| UnitSound::asked(&value, true).map(|sound| unit.sounds.extend(sound))),
    },
    ScriptField {
        name: "held_sound",
        read: |_| Dynamic::UNIT,
        write: Some(|unit, value| UnitSound::asked_to_hold(value).map(|sounds| unit.sounds.extend(sounds))),
    },
    ScriptField {
        name: "speech",
        read: |_| Dynamic::UNIT,
        write: Some(|unit, value| hear(unit, value, UnitSound::Said)),
    },
    ScriptField {
        name: "words",
        read: |_| Dynamic::UNIT,
        write: Some(|unit, value| UnitSound::asked_words(&value).map(|words| unit.sounds.extend(words))),
    },
    ScriptField {
        name: "music",
        read: |_| Dynamic::UNIT,
        write: Some(|unit, value| {
            if let Some(music) = MusicCall::asked(&value)? {
                unit.music = Some(music);
            }
            Ok(())
        }),
    },
    ScriptField {
        name: "rumble",
        read: |unit| {
            let pattern = unit.rumble.map(INT::from);
            pattern.map_or(Dynamic::UNIT, Dynamic::from_int)
        },
        write: Some(|unit, value| {
            if !value.is_unit() {
                let pattern = u32::try_from(whole_number(&value)?);
                unit.rumble = Some(pattern.map_err(|_| PATTERN)?);
            }
            Ok(())
        }),
    },
    ScriptField {
        name: "effect",
        read: |_| Dynamic::UNIT,
        write: Some(|unit, value| texts(value).map(|effects| unit.effects.extend(effects))),
    },
    ScriptField {
        name: "stops_time",
        read: |_| Dynamic::UNIT,
        write: Some(|unit, value| {
            if !value.is_unit() {
                unit.stops_time = u32::try_from(whole_number(&value)?).ok();
            }
            Ok(())
        }),
    },
    ScriptField {
        name: "time_is_stopped",
        read: |unit| unit.time_is_stopped.into(),
        write: None,
    },
    ScriptField {
        name: "camera",
        read: |_| Dynamic::UNIT,
        write: Some(|unit, value| {
            let request = CameraRequest::asked(value)?;
            if request.is_some() {
                unit.camera = request;
            }
            Ok(())
        }),
    },
];

/// Makes a unit heard, unless the script gives nothing.
fn hear(
    unit: &mut UnitState,
    value: Dynamic,
    sound: fn(ImmutableString) -> UnitSound,
) -> Result<(), &'static str> {
    if !value.is_unit() {
        unit.sounds.push(sound(text(value)?));
    }
    Ok(())
}
