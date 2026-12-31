use std::sync::Arc;

use capsule_script::convert::{number, text, texts, truth, whole_number};
use glam::Vec3;
use rhai::{Array, Dynamic, INT, ImmutableString};

use super::piece_state::PieceStates;
use super::{Bystander, Leaving, Projectile};
use crate::script::{ScriptField, given_vector};
use crate::unit::{UnitSound, aimable};

const VECTORS: &str = "a list of vectors";
const AGE: &str = "a number of ticks";
const UNIT: &str = "a unit";
const NO_RAY: &str = "nothing, for what is not a ray";

/// Everything the scripts can read in a projectile, and maybe change.
pub(crate) const PROJECTILE_FIELDS: &[ScriptField<Projectile>] = &[
    ScriptField {
        name: "name",
        read: |shot| shot.name.clone().into(),
        write: None,
    },
    ScriptField {
        name: "position",
        read: |shot| Dynamic::from(shot.position),
        write: Some(|shot, value| given_vector(value).map(|value| shot.position = value)),
    },
    ScriptField {
        name: "direction",
        read: |shot| Dynamic::from(shot.direction),
        write: Some(|shot, value| {
            given_vector(value).map(|way| shot.direction = way.normalize_or(shot.direction))
        }),
    },
    ScriptField {
        name: "tail",
        read: |shot| Dynamic::from(shot.tail.unwrap_or(shot.position)),
        write: Some(|shot, value| given_vector(value).map(|value| shot.tail = Some(value))),
    },
    ScriptField {
        name: "tip",
        read: |shot| Dynamic::from(shot.ray.as_ref().map_or(shot.position, |ray| ray.tip)),
        write: Some(|shot, value| {
            let ray = shot.ray.as_mut().ok_or(NO_RAY)?;
            ray.tip = given_vector(value)?;
            Ok(())
        }),
    },
    ScriptField {
        name: "strikes_along",
        read: |shot| {
            let ray = shot.ray.as_ref();
            ray.map_or(shot.strikes_along, |ray| ray.strikes).into()
        },
        write: Some(|shot, value| truth(&value).map(|value| shot.strikes_along = value)),
    },
    ScriptField {
        name: "height",
        read: |shot| Dynamic::from(shot.look.height),
        write: Some(|shot, value| {
            given_vector(value).map(|way| shot.look.height = way.normalize_or(shot.look.height))
        }),
    },
    ScriptField {
        name: "speed",
        read: |shot| shot.speed.into(),
        write: Some(|shot, value| number(&value).map(|value| shot.speed = value)),
    },
    ScriptField {
        name: "age",
        read: |shot| INT::from(shot.age()).into(),
        write: Some(|shot, value| {
            let age = u32::try_from(whole_number(&value)?).map_err(|_| AGE)?;
            shot.set_age(age);
            Ok(())
        }),
    },
    ScriptField {
        name: "locks_aim",
        read: |shot| shot.locks_aim.into(),
        write: Some(|shot, value| truth(&value).map(|value| shot.locks_aim = value)),
    },
    ScriptField {
        name: "velocity",
        read: |shot| Dynamic::from(shot.velocity()),
        write: None,
    },
    ScriptField {
        name: "gravity",
        read: |shot| shot.gravity().into(),
        write: None,
    },
    ScriptField {
        name: "is_still",
        read: |shot| shot.is_still.into(),
        write: Some(|shot, value| truth(&value).map(|value| shot.is_still = value)),
    },
    ScriptField {
        name: "size",
        read: |shot| shot.size().into(),
        write: Some(|shot, value| number(&value).map(|value| shot.resize(value))),
    },
    ScriptField {
        name: "scale",
        read: |shot| shot.scale().into(),
        write: None,
    },
    ScriptField {
        name: "bulk",
        read: |shot| shot.profile.borg.body.bulk.into(),
        write: None,
    },
    ScriptField {
        name: "weight",
        read: |shot| shot.weight.into(),
        write: Some(|shot, value| number(&value).map(|value| shot.weight = value)),
    },
    ScriptField {
        name: "turn",
        read: |shot| Dynamic::from(shot.look.turn),
        write: Some(|shot, value| given_vector(value).map(|value| shot.look.turn = value)),
    },
    ScriptField {
        name: "facing",
        read: |shot| Dynamic::from(shot.look.facing.unwrap_or(shot.direction)),
        write: Some(|shot, value| {
            let way = Some(value).filter(|value| !value.is_unit());
            let way = way.map(given_vector).transpose()?;
            shot.look.facing = way.and_then(Vec3::try_normalize);
            Ok(())
        }),
    },
    ScriptField {
        name: "stretch",
        read: |shot| Dynamic::from(shot.look.stretch),
        write: Some(|shot, value| given_vector(value).map(|value| shot.look.stretch = value)),
    },
    ScriptField {
        name: "pieces",
        read: |_| Dynamic::UNIT,
        write: Some(|shot, value| PieceStates::asked(value).map(|value| shot.pieces = value)),
    },
    ScriptField {
        name: "spun",
        read: |shot| shot.look.spun.map_or(Dynamic::UNIT, Dynamic::from),
        write: Some(|shot, value| number(&value).map(|value| shot.look.spun = Some(value))),
    },
    ScriptField {
        name: "opacity",
        read: |shot| shot.look.opacity.into(),
        write: Some(|shot, value| number(&value).map(|value| shot.look.opacity = value.clamp(0.0, 1.0))),
    },
    ScriptField {
        name: "glow",
        read: |shot| Dynamic::from(shot.look.glow),
        write: Some(|shot, value| given_vector(value).map(|value| shot.look.glow = value)),
    },
    ScriptField {
        name: "shift",
        read: |shot| Dynamic::from(shot.look.shift),
        write: Some(|shot, value| given_vector(value).map(|value| shot.look.shift = value)),
    },
    ScriptField {
        name: "swing",
        read: |shot| shot.swing.name.clone().into(),
        write: Some(|shot, value| text(value).map(|value| shot.start_swing(value))),
    },
    ScriptField {
        name: "later_swing",
        read: |shot| {
            let later = shot
                .definition()
                .and_then(|definition| definition.later_swing.as_deref());
            later.unwrap_or_default().into()
        },
        write: None,
    },
    ScriptField {
        name: "joint",
        read: |shot| {
            let joint = shot.joint.and_then(|joint| INT::try_from(joint).ok());
            joint.map_or(Dynamic::UNIT, Dynamic::from_int)
        },
        write: Some(|shot, value| whole_number(&value).map(|value| shot.joint = usize::try_from(value).ok())),
    },
    ScriptField {
        name: "leaves",
        read: |_| Array::new().into(),
        write: Some(|shot, value| {
            let asked = Leaving::asked(shot, value)?;
            shot.left.extend(asked);
            Ok(())
        }),
    },
    ScriptField {
        name: "spends",
        read: |_| Array::new().into(),
        write: Some(|shot, value| {
            texts(value).map(|names| {
                shot.spent
                    .extend(names.into_iter().filter(|name| !name.is_empty()))
            })
        }),
    },
    ScriptField {
        name: "regains",
        read: |_| Array::new().into(),
        write: Some(|shot, value| texts(value).map(|names| shot.regained.extend(names))),
    },
    ScriptField {
        name: "opens",
        read: |_| ImmutableString::new().into(),
        write: Some(|shot, value| {
            text(value).map(|name| shot.opened.extend(Some(name).filter(|name| !name.is_empty())))
        }),
    },
    ScriptField {
        name: "effect",
        read: |_| Dynamic::UNIT,
        write: Some(|shot, value| texts(value).map(|effects| shot.effects.extend(effects))),
    },
    ScriptField {
        name: "sound",
        read: |_| Dynamic::UNIT,
        write: Some(|shot, value| UnitSound::asked(&value, false).map(|sound| shot.sounds.extend(sound))),
    },
    ScriptField {
        name: "near_sound",
        read: |_| Dynamic::UNIT,
        write: Some(|shot, value| UnitSound::asked(&value, true).map(|sound| shot.sounds.extend(sound))),
    },
    ScriptField {
        name: "held_sound",
        read: |_| Dynamic::UNIT,
        write: Some(|shot, value| {
            let sound = Some(value).filter(|value| !value.is_unit()).map(text).transpose();
            sound.map(|sound| shot.sounds.extend(sound.map(UnitSound::Held)))
        }),
    },
    ScriptField {
        name: "restarted_sound",
        read: |_| Dynamic::UNIT,
        write: Some(|shot, value| {
            let sound = Some(value).filter(|value| !value.is_unit()).map(text).transpose();
            sound.map(|sound| shot.sounds.extend(sound.map(UnitSound::Restarted)))
        }),
    },
    ScriptField {
        name: "ticks",
        read: |shot| INT::from(shot.ticks).into(),
        write: None,
    },
    ScriptField {
        name: "phase",
        read: |shot| shot.conduct.phase.clone().into(),
        write: None,
    },
    ScriptField {
        name: "phase_ticks",
        read: |shot| INT::from(shot.conduct.ticks).into(),
        write: None,
    },
    ScriptField {
        name: "delay",
        read: |shot| shot.delay.into(),
        write: None,
    },
    ScriptField {
        name: "is_gone",
        read: |shot| shot.is_gone().into(),
        write: Some(|shot, value| {
            truth(&value).map(|is_gone| {
                if is_gone {
                    shot.vanish();
                }
            })
        }),
    },
    ScriptField {
        name: "has_struck",
        read: |shot| shot.has_struck.into(),
        write: None,
    },
    ScriptField {
        name: "health",
        read: |shot| shot.health().map_or(Dynamic::UNIT, Dynamic::from),
        write: None,
    },
    ScriptField {
        name: "full_health",
        read: |shot| {
            let health = shot.definition().and_then(|definition| definition.health);
            health.map_or(Dynamic::UNIT, Dynamic::from)
        },
        write: None,
    },
    ScriptField {
        name: "is_struck",
        read: |shot| shot.is_struck.into(),
        write: None,
    },
    ScriptField {
        name: "is_renewed",
        read: |shot| shot.is_renewed.into(),
        write: None,
    },
    ScriptField {
        name: "is_called",
        read: |shot| shot.is_called.into(),
        write: None,
    },
    ScriptField {
        name: "spares_owner",
        read: |shot| shot.spares_owner.into(),
        write: Some(|shot, value| truth(&value).map(|value| shot.spares_owner = value)),
    },
    ScriptField {
        name: "ends_as",
        read: |shot| {
            let names = shot.definition().map(|definition| definition.ends_as.values());
            let names = names.into_iter().flatten();
            names
                .map(|name| Dynamic::from(name.clone()))
                .collect::<Array>()
                .into()
        },
        write: None,
    },
    ScriptField {
        name: "owner",
        read: |shot| shot.dealings.seen(Some(shot.owner)),
        write: None,
    },
    ScriptField {
        name: "joins",
        read: |_| Dynamic::UNIT,
        write: Some(|shot, value| {
            if !value.is_unit() {
                let owner: Bystander = value.try_cast().ok_or(UNIT)?;
                shot.join(owner.id(), owner.team(), Arc::clone(owner.profile()));
            }
            Ok(())
        }),
    },
    ScriptField {
        name: "is_abandoned",
        read: |shot| shot.is_abandoned.into(),
        write: None,
    },
    ScriptField {
        name: "is_lost",
        read: |shot| shot.is_lost.into(),
        write: Some(|shot, value| truth(&value).map(|value| shot.is_lost = value)),
    },
    ScriptField {
        name: "kin",
        read: |shot| shot.dealings.kin(&shot.profile).into(),
        write: None,
    },
    ScriptField {
        name: "target",
        read: |shot| shot.dealings.seen(shot.target()),
        write: None,
    },
    ScriptField {
        name: "units",
        read: |shot| shot.dealings.units().into(),
        write: None,
    },
    ScriptField {
        name: "struck_unit",
        read: |shot| shot.dealings.struck_unit(),
        write: None,
    },
    ScriptField {
        name: "grips",
        read: |shot| shot.dealings.held_unit().is_some().into(),
        write: Some(|shot, value| truth(&value).map(|grips| shot.dealings.grip(grips, shot.position))),
    },
    ScriptField {
        name: "held",
        read: |shot| shot.dealings.seen(shot.dealings.held_unit()),
        write: None,
    },
    ScriptField {
        name: "held_place",
        read: |shot| Dynamic::from(shot.dealings.held_place().unwrap_or(shot.position)),
        write: None,
    },
    ScriptField {
        name: "pushes",
        read: |_| Array::new().into(),
        write: Some(|shot, value| shot.dealings.shove(value)),
    },
    ScriptField {
        name: "contact",
        read: |shot| Dynamic::from(shot.contact.unwrap_or(shot.position)),
        write: None,
    },
    ScriptField {
        name: "has_met_guard",
        read: |shot| shot.has_met_guard.into(),
        write: None,
    },
    ScriptField {
        name: "has_struck_obstacle",
        read: |shot| shot.has_struck_obstacle.into(),
        write: None,
    },
    ScriptField {
        name: "is_swallowed",
        read: |shot| shot.is_swallowed.into(),
        write: None,
    },
    ScriptField {
        name: "has_met_wall",
        read: |shot| shot.has_met_wall.into(),
        write: None,
    },
    ScriptField {
        name: "is_against_wall",
        read: |shot| (shot.wall_push != Vec3::ZERO).into(),
        write: None,
    },
    ScriptField {
        name: "is_carried",
        read: |shot| shot.support.is_some().into(),
        write: None,
    },
    ScriptField {
        name: "wall_push",
        read: |shot| Dynamic::from(shot.wall_push),
        write: None,
    },
    ScriptField {
        name: "is_harmless",
        read: |shot| shot.is_harmless.into(),
        write: Some(|shot, value| truth(&value).map(|value| shot.is_harmless = value)),
    },
    ScriptField {
        name: "is_outside",
        read: |shot| shot.is_outside.into(),
        write: None,
    },
    ScriptField {
        name: "is_over",
        read: |shot| shot.is_over().into(),
        write: None,
    },
    ScriptField {
        name: "goal",
        read: |shot| shot.goal.map_or(Dynamic::UNIT, Dynamic::from),
        write: Some(|shot, value| aimable(value).map(|goal| shot.aim(goal))),
    },
    ScriptField {
        name: "has_target",
        read: |shot| shot.goal.is_some().into(),
        write: Some(|shot, value| {
            truth(&value).map(|has_target| {
                if !has_target {
                    shot.lose_target();
                }
            })
        }),
    },
    ScriptField {
        name: "follows",
        read: |shot| shot.target.is_some().into(),
        write: Some(|shot, value| truth(&value).map(|follows| shot.wants_target = Some(follows))),
    },
    ScriptField {
        name: "target_point",
        read: |shot| Dynamic::from(shot.goal.map_or(shot.position, |target| target.centre)),
        write: None,
    },
    ScriptField {
        name: "target_radius",
        read: |shot| shot.goal.map_or(0.0, |target| target.radius).into(),
        write: None,
    },
    ScriptField {
        name: "target_hip_height",
        read: |shot| shot.goal.map_or(0.0, |target| target.hip_height).into(),
        write: None,
    },
    ScriptField {
        name: "has_host",
        read: |shot| shot.host.is_some_and(|host| host.is_there).into(),
        write: None,
    },
    ScriptField {
        name: "host_is_ally",
        read: |shot| shot.host.is_some_and(|host| host.is_ally).into(),
        write: None,
    },
    ScriptField {
        name: "host_position",
        read: |shot| Dynamic::from(shot.host.map_or(shot.position, |host| host.position)),
        write: None,
    },
    ScriptField {
        name: "host_height",
        read: |shot| shot.host.map_or(0.0, |host| host.height).into(),
        write: None,
    },
    ScriptField {
        name: "host_aim",
        read: |shot| Dynamic::from(shot.host.map_or(shot.position, |host| host.aim_point)),
        write: None,
    },
    ScriptField {
        name: "is_safe",
        read: |shot| shot.is_safe.into(),
        write: Some(|shot, value| truth(&value).map(|value| shot.is_safe = value)),
    },
    ScriptField {
        name: "can_be_aimed_at",
        read: |shot| shot.can_be_aimed_at.into(),
        write: Some(|shot, value| truth(&value).map(|value| shot.can_be_aimed_at = value)),
    },
    ScriptField {
        name: "is_fading",
        read: |shot| shot.is_fading().into(),
        write: None,
    },
    ScriptField {
        name: "is_pulling",
        read: |shot| shot.is_pulling.into(),
        write: Some(|shot, value| truth(&value).map(|value| shot.is_pulling = value)),
    },
    ScriptField {
        name: "is_replaced",
        read: |shot| shot.is_replaced.into(),
        write: None,
    },
    ScriptField {
        name: "home",
        read: |shot| Dynamic::from(shot.at_home(offset(shot))),
        write: None,
    },
    ScriptField {
        name: "link_place",
        read: |shot| Dynamic::from(shot.link_place()),
        write: Some(|shot, value| maybe_vector(value).map(|place| shot.strand.start = place)),
    },
    ScriptField {
        name: "link_points",
        read: |shot| {
            let bends = shot.strand.bends.iter().copied();
            bends.map(Dynamic::from).collect::<Array>().into()
        },
        write: Some(|shot, value| {
            let bends = value.into_typed_array::<Dynamic>().map_err(|_| VECTORS)?;
            shot.strand.bends = bends.into_iter().map(given_vector).collect::<Result<_, _>>()?;
            Ok(())
        }),
    },
    ScriptField {
        name: "link_end",
        read: |shot| Dynamic::from(shot.strand.end.unwrap_or(shot.position)),
        write: Some(|shot, value| maybe_vector(value).map(|place| shot.strand.end = place)),
    },
    ScriptField {
        name: "home_direction",
        read: |shot| Dynamic::from(shot.along_home(axis(shot))),
        write: None,
    },
    ScriptField {
        name: "home_height",
        read: |shot| Dynamic::from(shot.along_home(height_axis(shot))),
        write: None,
    },
    ScriptField {
        name: "extra",
        read: |shot| shot.extra.clone(),
        write: None,
    },
];

/// Place it leaves from, along the axes of its joint.
fn offset(shot: &Projectile) -> Vec3 {
    let definition = shot.definition();
    definition.map_or(Vec3::ZERO, |definition| definition.offset.into())
}

/// Direction it leaves in, along the axes of its joint.
fn axis(shot: &Projectile) -> Vec3 {
    let axis = shot.definition().and_then(|definition| definition.axis);
    axis.map_or(Vec3::Z, Vec3::from)
}

/// Direction of its height, along the axes of its joint.
fn height_axis(shot: &Projectile) -> Vec3 {
    let axis = shot.definition().and_then(|definition| definition.height_axis);
    axis.map_or(Vec3::Y, Vec3::from)
}

/// A vector, or nothing.
fn maybe_vector(value: Dynamic) -> Result<Option<Vec3>, &'static str> {
    Some(value)
        .filter(|value| !value.is_unit())
        .map(given_vector)
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_is_there_once() {
        let mut names: Vec<_> = PROJECTILE_FIELDS.iter().map(|field| field.name).collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count);
    }
}
