use glam::{Vec3, Vec3Swizzles};
use rhai::{Array, Dynamic};

use crate::angle::Heading;
use crate::script::ScriptField;
use crate::unit::{UnitState, aimable};

/// What it aims at.
pub(super) const TARGET_FIELDS: &[ScriptField<UnitState>] = &[
    ScriptField {
        name: "aim_origin",
        read: |unit| Dynamic::from(unit.aim_origin),
        write: None,
    },
    ScriptField {
        name: "aim_point",
        read: |unit| Dynamic::from(unit.aim_point),
        write: None,
    },
    ScriptField {
        name: "hips",
        read: |unit| Dynamic::from(unit.hips),
        write: None,
    },
    ScriptField {
        name: "foes",
        read: |unit| {
            let foes = unit.foes.iter().map(|&foe| Dynamic::from(foe));
            foes.collect::<Array>().into()
        },
        write: None,
    },
    ScriptField {
        name: "target",
        read: |unit| {
            let aimed = unit.target.map(|target| target.what);
            let mut foes = unit.foes.iter();
            let foe = foes.find(|foe| aimed == Some(foe.what));
            foe.map_or(Dynamic::UNIT, |&foe| Dynamic::from(foe))
        },
        write: Some(|unit, value| {
            let origin = unit.target.map_or(unit.position, |target| target.origin);
            // A unit only knows its foes this way, never its allies.
            let target = aimable(value)?.map(|foe| foe.seen_from(origin, false));
            unit.aim(target, origin);
            Ok(())
        }),
    },
    ScriptField {
        name: "has_target",
        read: |unit| unit.known_target().is_some().into(),
        write: None,
    },
    ScriptField {
        name: "target_heading",
        read: |unit| {
            let way = unit.way_from_feet();
            Heading::of(way.xz()).in_steps().degrees().into()
        },
        write: None,
    },
    // The heading of the target once the unit has glided on in this tick.
    ScriptField {
        name: "target_heading_after_glide",
        read: |unit| {
            let way = unit.way_after_glide();
            Heading::of(way.xz()).in_steps().degrees().into()
        },
        write: None,
    },
    ScriptField {
        name: "target_distance",
        read: |unit| (unit.way_from_start().xz().length() / unit.size).into(),
        write: None,
    },
    // What is left of the way along the ground once the clip has taken the unit in this tick.
    ScriptField {
        name: "target_distance_left",
        read: |unit| (unit.way_from_feet().xz().length() / unit.size).into(),
        write: None,
    },
    ScriptField {
        name: "target_gap",
        read: |unit| (unit.way_from_start().length() / unit.size).into(),
        write: None,
    },
    ScriptField {
        name: "target_is_ally",
        read: |unit| unit.known_target().is_some_and(|target| target.is_ally).into(),
        write: None,
    },
    ScriptField {
        name: "target_rise",
        read: |unit| {
            let rise = unit.known_target().map(|target| target.feet.y - unit.position.y);
            rise.unwrap_or_default().into()
        },
        write: None,
    },
    ScriptField {
        name: "target_body_height",
        read: |unit| unit.known_target().map_or(0.0, |target| target.height).into(),
        write: None,
    },
    ScriptField {
        name: "touches_target",
        read: |unit| unit.touches_target.into(),
        write: None,
    },
    // What a unit touches as it moves is only told once it has moved again.
    ScriptField {
        name: "was_touching_target",
        read: |unit| unit.was_touching_target.into(),
        write: None,
    },
    ScriptField {
        name: "target_height",
        read: |unit| unit.way_from_aim().y.into(),
        write: None,
    },
    ScriptField {
        name: "target_pitch",
        read: |unit| pitch_of(unit.way_from_aim()).into(),
        write: None,
    },
    ScriptField {
        name: "target_climb",
        read: |unit| pitch_of(unit.way_from_feet()).into(),
        write: None,
    },
    ScriptField {
        name: "target_tilt",
        read: |unit| pitch_of(unit.way_from_hips()).into(),
        write: None,
    },
    ScriptField {
        name: "hips_pitch",
        read: |unit| pitch_of(unit.hips_way).into(),
        write: None,
    },
];

/// How far up a way goes, in degrees.
fn pitch_of(way: Vec3) -> f32 {
    libm::atan2f(way.y, way.xz().length()).to_degrees()
}
