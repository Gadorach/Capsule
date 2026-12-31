use capsule_script::convert::{number, truth, whole_number};
use rhai::Dynamic;

use crate::angle::Heading;
use crate::script::{ScriptField, given_vector};
use crate::unit::UnitState;

/// How it moves, and where it stands.
pub(super) const MOTION_FIELDS: &[ScriptField<UnitState>] = &[
    ScriptField {
        name: "speed",
        read: |unit| unit.speed.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.speed = value)),
    },
    ScriptField {
        name: "vertical_speed",
        read: |unit| unit.vertical_speed.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.vertical_speed = value)),
    },
    ScriptField {
        name: "acceleration",
        read: |unit| unit.acceleration.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.acceleration = value)),
    },
    ScriptField {
        name: "gravity",
        read: |unit| unit.gravity.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.gravity = value)),
    },
    ScriptField {
        name: "heading",
        read: |unit| unit.heading.degrees().into(),
        write: Some(|unit, value| number(&value).map(|value| unit.heading = Heading::from_degrees(value))),
    },
    ScriptField {
        name: "position",
        read: |unit| Dynamic::from(unit.position),
        write: Some(|unit, value| given_vector(value).map(|value| unit.position = value)),
    },
    ScriptField {
        name: "facing",
        read: |unit| unit.facing.degrees().into(),
        write: Some(|unit, value| number(&value).map(|value| unit.facing = Heading::from_degrees(value))),
    },
    ScriptField {
        name: "pitch",
        read: |unit| unit.pitch.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.pitch = value)),
    },
    ScriptField {
        name: "tilt",
        read: |unit| unit.tilt.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.tilt = value)),
    },
    ScriptField {
        name: "roll",
        read: |unit| unit.roll.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.roll = value)),
    },
    ScriptField {
        name: "drift",
        read: |unit| unit.drift.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.drift = value)),
    },
    ScriptField {
        name: "flies",
        read: |unit| unit.flies.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.flies = value)),
    },
    ScriptField {
        name: "keeps_ground",
        read: |unit| unit.keeps_ground.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.keeps_ground = value)),
    },
    ScriptField {
        name: "stays_put",
        read: |unit| unit.stays_put.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.stays_put = value)),
    },
    ScriptField {
        name: "ends_at_once",
        read: |unit| unit.ends_at_once.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.ends_at_once = value)),
    },
    ScriptField {
        name: "clip_goes_ahead",
        read: |unit| unit.clip_goes_ahead.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.clip_goes_ahead = value)),
    },
    ScriptField {
        name: "clip_comes_last",
        read: |unit| unit.clip_comes_last.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.clip_comes_last = value)),
    },
    ScriptField {
        name: "glide",
        read: |unit| unit.glide.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.glide = value)),
    },
    ScriptField {
        name: "gauge",
        read: |unit| unit.gauge.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.gauge = value)),
    },
    ScriptField {
        name: "air_jumps",
        read: |unit| unit.air_jumps.into(),
        write: Some(|unit, value| whole_number(&value).map(|value| unit.air_jumps = value)),
    },
    ScriptField {
        name: "slope_limit",
        read: |unit| unit.slope_limit.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.slope_limit = value)),
    },
    ScriptField {
        name: "x",
        read: |unit| unit.position.x.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.position.x = value)),
    },
    ScriptField {
        name: "y",
        read: |unit| unit.position.y.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.position.y = value)),
    },
    ScriptField {
        name: "z",
        read: |unit| unit.position.z.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.position.z = value)),
    },
    ScriptField {
        name: "passes_walls",
        read: |unit| unit.layer().passes_walls.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.layer_mut().passes_walls = value)),
    },
    ScriptField {
        name: "grounded",
        read: |unit| unit.grounded.into(),
        write: None,
    },
    ScriptField {
        name: "stands_on_carrier",
        read: |unit| unit.stands_on_carrier().into(),
        write: None,
    },
    ScriptField {
        name: "floor_gap",
        read: |unit| unit.floor_gap.into(),
        write: None,
    },
    ScriptField {
        name: "air_ticks",
        read: |unit| unit.air_ticks.into(),
        write: None,
    },
    ScriptField {
        name: "floor_ticks",
        read: |unit| unit.floor_ticks.into(),
        write: None,
    },
    ScriptField {
        name: "airborne",
        read: |unit| {
            unit.layer()
                .sequence
                .airborne
                .map_or(Dynamic::UNIT, Dynamic::from_bool)
        },
        write: None,
    },
    ScriptField {
        name: "boosts",
        read: |unit| {
            unit.layer()
                .sequence
                .boosts
                .map_or(Dynamic::UNIT, Dynamic::from_bool)
        },
        write: None,
    },
    ScriptField {
        name: "leads_to",
        read: |unit| unit.leads_to.map_or(Dynamic::UNIT, Dynamic::from),
        write: Some(|unit, value| {
            unit.leads_to = if value.is_unit() {
                None
            } else {
                Some(given_vector(value)?)
            };
            Ok(())
        }),
    },
    ScriptField {
        name: "spin",
        read: |unit| unit.spin.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.spin = value)),
    },
    ScriptField {
        name: "shift",
        read: |unit| Dynamic::from(unit.shift),
        write: Some(|unit, value| given_vector(value).map(|value| unit.shift = value)),
    },
    ScriptField {
        name: "stride",
        read: |unit| unit.stride.into(),
        write: Some(|unit, value| number(&value).map(|value| unit.stride = value.max(0.0))),
    },
    ScriptField {
        name: "rebound",
        read: |unit| {
            let rebound = unit.rebound.map(|heading| heading.degrees().into());
            rebound.unwrap_or(Dynamic::UNIT)
        },
        write: None,
    },
    ScriptField {
        name: "is_wedged",
        read: |unit| unit.is_wedged.into(),
        write: None,
    },
    ScriptField {
        name: "is_pushed",
        read: |unit| unit.outside_push.is_felt().into(),
        write: None,
    },
    ScriptField {
        name: "treads",
        read: |unit| unit.body.treads.into(),
        write: Some(|unit, value| truth(&value).map(|value| unit.body.treads |= value)),
    },
];
