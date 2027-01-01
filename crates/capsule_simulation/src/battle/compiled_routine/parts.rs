//! Stock attachment routines. Compute each change against the same input
//! pose and commit only after the whole assignment can be evaluated.
use super::{BorgDefinition, PartChange, UnitScope};
use crate::script::difference;
use capsule_content::definition::borg::part::PartDefinition;
use glam::Vec3;
use smallvec::SmallVec;

fn apply(
    s: &mut UnitScope,
    borg: &BorgDefinition,
    key: Option<&str>,
    update: impl Fn(&UnitScope, &PartDefinition, Option<PartChange>) -> Option<PartChange>,
) -> Option<()> {
    let mut changes = SmallVec::<[(&String, PartChange); 4]>::new();
    for (name, part) in &borg.parts {
        // Parts with no extra table are absent from the script's loop body.
        if part.extra.is_empty() || key.is_some_and(|k| !part.extra.contains_key(k)) {
            continue;
        }
        let previous = s.unit().part_changes.get(name).copied();
        changes.push((name, update(s, part, previous)?));
    }
    let current = &mut s.unit_mut().part_changes;
    for (name, change) in changes {
        if let Some(slot) = current.get_mut(name) {
            *slot = change;
        } else {
            current.insert(name.clone(), change);
        }
    }
    Some(())
}

fn scalar(value: &toml::Value) -> Option<f32> {
    let v = value.as_float()? as f32;
    v.is_finite().then_some(v)
}

pub(super) fn spring(s: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    apply(s, borg, Some("spring"), |s, part, previous| {
        let rule = part.extra.get("spring")?.as_table()?;
        let name = rule.get("charge")?.as_str()?;
        let charges = s.memory().get("charges")?.as_map_ref().ok()?;
        let ready = if let Some(charge) = charges.get(name) {
            let gathered = charge.as_map_ref().ok()?.get("gathered")?.as_float().ok()?;
            difference(gathered, borg.weapons.get(name)?.charge?) > -f32::EPSILON
        } else {
            false
        };
        let size = match previous {
            Some(change) => {
                let size = change.size?;
                if size != Vec3::splat(size.x) {
                    return None;
                }
                size.x
            }
            None => 1.,
        };
        let aim = if difference(size, 1.) > f32::EPSILON {
            1.
        } else {
            scalar(rule.get("aim")?)?
        };
        let size = size + (aim - size) * scalar(rule.get("share")?)?;
        let visible = s.unit().layer().sequence.equipment != 0 || ready;
        // This assignment replaces the whole entry, unlike turning and gliding.
        Some(PartChange {
            size: Some(Vec3::splat(if visible { size } else { 0. })),
            ..Default::default()
        })
    })
}

pub(super) fn turn(s: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    apply(s, borg, None, |s, part, previous| {
        let u = s.unit();
        let layer = u.layer();
        let weapon = layer.sequence.weapon as usize;
        let mut change = previous.unwrap_or_default();
        if let Some(turn) = part.extra.get("turning") {
            let turn = turn.as_table()?;
            let axis = usize::try_from(turn.get("axis")?.as_integer()?).ok()?;
            if axis >= 3 {
                return None;
            }
            let hurries = if let Some(names) = turn.get("hurried_in") {
                let name = layer
                    .sequence
                    .name
                    .as_deref()
                    .filter(|n| !n.is_empty())
                    .or_else(|| layer.animation.current().map(|c| c.clip.as_str()))
                    .unwrap_or("");
                names.as_array()?.iter().any(|v| v.as_str() == Some(name))
            } else {
                matches!(
                    u.body.stance.as_str(),
                    "shooting" | "striking" | "stepping" | "boosting"
                )
            };
            let speed = if let Some(speeds) = turn.get("speeds") {
                speeds.as_array()?.get(weapon)?
            } else if hurries && turn.contains_key("hurried") {
                turn.get("hurried")?
            } else {
                turn.get("usual")?
            };
            let mut rotation = change.rotation.unwrap_or_else(|| part.rotation.into());
            rotation[axis] = (rotation[axis] + scalar(speed)? * u.tempo) % 360.;
            change.rotation = Some(rotation);
        }
        if let Some(run) = part.extra.get("running") {
            let pace = run.get("paces")?.as_array()?.get(weapon)?;
            change.pace = Some(scalar(pace)? * u.tempo);
        }
        Some(change)
    })
}

pub(super) fn glide(s: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    apply(s, borg, Some("glides"), |s, part, previous| {
        let rule = part.extra.get("glides")?.as_table()?;
        if rule.contains_key("sizes") {
            return None;
        }
        let mut change = previous.unwrap_or_default();
        let seq = &s.unit().layer().sequence;
        let away = i64::from(seq.weapon) == rule.get("weapon")?.as_integer()?
            && i64::from(seq.equipment) == rule.get("equipment")?.as_integer()?;
        let goal = if away {
            let [x, y, z] = rule.get("to")?.as_array()?.as_slice() else {
                return None;
            };
            Vec3::new(scalar(x)?, scalar(y)?, scalar(z)?)
        } else {
            part.translation.into()
        };
        let place = change.translation.unwrap_or_else(|| part.translation.into());
        change.translation = Some(place + (goal - place) * scalar(rule.get("share")?)?);
        Some(change)
    })
}
