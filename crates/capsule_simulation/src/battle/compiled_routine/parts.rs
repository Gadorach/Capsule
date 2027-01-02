//! Stock attachment routines. Compute each change against the same input
//! pose and commit only after the whole assignment can be evaluated.
use super::{BorgDefinition, PartChange, UnitScope};
use crate::angle::Heading;
use crate::script::difference;
use capsule_content::definition::borg::part::PartDefinition;
use glam::Vec3;
use rhai::{Dynamic, INT, Map};
use smallvec::SmallVec;

fn apply(
    s: &mut UnitScope,
    borg: &BorgDefinition,
    include: impl Fn(&PartDefinition) -> bool,
    update: impl Fn(&UnitScope, &PartDefinition, Option<PartChange>) -> Option<PartChange>,
) -> Option<()> {
    let mut changes = SmallVec::<[(&String, PartChange); 4]>::new();
    for (name, part) in &borg.parts {
        if !include(part) {
            continue;
        }
        let previous = s.unit().part_changes.get(name).copied();
        changes.push((name, update(s, part, previous)?));
    }
    commit(s, changes);
    Some(())
}

fn commit<'a>(s: &mut UnitScope, changes: impl IntoIterator<Item = (&'a String, PartChange)>) {
    let current = &mut s.unit_mut().part_changes;
    for (name, change) in changes {
        if let Some(slot) = current.get_mut(name) {
            *slot = change;
        } else {
            current.insert(name.clone(), change);
        }
    }
}

fn scalar(value: &toml::Value) -> Option<f32> {
    let v = value.as_float()? as f32;
    v.is_finite().then_some(v)
}

// Armour that simply appears has no growth curve or equipment overrides.
// Replace each size at its authored delay. Mixed sets still use the script.
pub(super) fn appearing_armour(s: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    let armour = s.memory().get("armour")?.as_map_ref().ok()?;
    if armour.len() != 2 {
        return None;
    }
    let ticks = armour.get("ticks")?.as_float().ok()? + s.unit().tempo;
    let old = armour.get("sizes")?.as_map_ref().ok()?;
    let mut sizes = Map::new();
    let mut changes = SmallVec::<[(&String, PartChange); 12]>::new();
    for (name, part) in &borg.parts {
        let Some(rule) = part.extra.get("armour") else {
            continue;
        };
        let rule = rule.as_table()?;
        if rule.get("comes")?.as_str()? != "appears"
            || rule.contains_key("shown")
            || rule.get("growing")?.as_integer()? <= 0
        {
            return None;
        }
        let delay = i16::try_from(rule.get("delay")?.as_integer()?).ok()?;
        let size = if ticks - f32::from(delay.max(1)) > -f32::EPSILON {
            1_f32
        } else {
            0.
        };
        sizes.insert(name.as_str().into(), Dynamic::from_array(vec![size.into(); 3]));
        changes.push((
            name,
            PartChange {
                size: Some(Vec3::splat(size)),
                ..Default::default()
            },
        ));
    }
    if !old.keys().all(|name| sizes.contains_key(name)) {
        return None;
    }
    drop(old);
    drop(armour);
    commit(s, changes);
    s.remember(
        "armour",
        Map::from([("ticks".into(), ticks.into()), ("sizes".into(), sizes.into())]).into(),
    );
    Some(())
}

pub(super) fn hand(s: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    let rule = borg.extra.get("usual_hand")?.as_table()?;
    let stays = if let Some(weapons) = rule.get("weapons") {
        let weapon = INT::from(s.unit().layer().sequence.weapon);
        let mut found = false;
        for value in weapons.as_array()? {
            found |= value.as_integer()? == weapon;
        }
        found
    } else {
        rule.get("between_attacks")?.as_bool()? && !super::attacking(s.unit())
    };
    if stays {
        let (name, part) = borg.parts.get_key_value("left_hand")?;
        let change = PartChange {
            part: Some(part.part),
            ..Default::default()
        };
        commit(s, [(name, change)]);
    } else {
        s.unit_mut().part_changes.remove("left_hand");
    }
    Some(())
}

// Only the held launcher advances. Stowed loads keep their last size in
// both script memory and the pose, including a load hidden after firing.
pub(super) fn loaded(s: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    let mut loads = s.memory().get("loads")?.as_map_ref().ok()?.clone();
    let kept = s.memory().get("kept_weapon")?.as_map_ref().ok()?;
    let held = kept.get("held")?.as_int().ok()?;
    for (name, part) in &borg.parts {
        let Some(rule) = part.extra.get("loaded") else {
            continue;
        };
        let weapon = rule.get("weapon")?.as_integer()?;
        if held != weapon {
            continue;
        }
        let load = loads.entry(name.as_str().into()).or_insert_with(|| {
            Map::from([
                ("size".into(), 0_f32.into()),
                ("aim".into(), 1_f32.into()),
                ("is_empty".into(), Dynamic::FALSE),
            ])
            .into()
        });
        let mut load = load.as_map_mut().ok()?;
        let mut empty = load.get("is_empty")?.as_bool().ok()?;
        let mut leaves = false;
        if kept.get("is_named")?.as_bool().ok()? {
            let taken = kept.get("after")?.as_int().ok()? != weapon;
            let equipment = kept.get("equipment")?.as_int().ok()?;
            if equipment == rule.get("full")?.as_integer()? {
                leaves = taken;
                empty = false;
            } else if equipment == rule.get("shot")?.as_integer()? {
                leaves = true;
                empty = false;
            } else if equipment == rule.get("empty")?.as_integer()? {
                empty = taken;
            }
        }
        let mut size = load.get("size")?.as_float().ok()?;
        let mut aim = load.get("aim")?.as_float().ok()?;
        size += (aim - size) * scalar(rule.get("share")?)?;
        if leaves || empty || s.unit().ammunition.get(rule.get("needs")?.as_str()?)?.count == 0 {
            size = 0.;
        }
        if difference(size, 1.) < -f32::EPSILON {
            aim = scalar(rule.get("aim")?)?;
        }
        if difference(size, scalar(rule.get("large")?)?) > -f32::EPSILON {
            aim = 1.;
        }
        *load.get_mut("size")? = size.into();
        *load.get_mut("aim")? = aim.into();
        *load.get_mut("is_empty")? = empty.into();
    }
    drop(kept);
    let mut changes = SmallVec::<[(&String, PartChange); 2]>::new();
    for (name, value) in &loads {
        let (name, _) = borg.parts.get_key_value(name.as_str())?;
        let size = value.as_map_ref().ok()?.get("size")?.as_float().ok()?;
        changes.push((
            name,
            PartChange {
                size: Some(Vec3::splat(size)),
                ..Default::default()
            },
        ));
    }
    commit(s, changes);
    s.remember("loads", loads.into());
    Some(())
}

// The start script sets the angles. Only joints with an increment need
// the tick script; leave the current pose alone for fixed-angle saucers.
pub(super) fn fixed_joints(_: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    for rule in borg.extra.get("turning_joints")?.as_table()?.values() {
        if rule.as_table()?.contains_key("by") {
            return None;
        }
    }
    Some(())
}

pub(super) fn sabres(s: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    let mut sabres = s.memory().get("sabres")?.as_map_ref().ok()?.clone();
    let sequence = &s.unit().layer().sequence;
    let equipment = INT::from(sequence.equipment);
    let weapon = INT::from(sequence.weapon);
    let mut changes = SmallVec::<[(&String, PartChange); 2]>::new();
    for (name, part) in &borg.parts {
        let Some(rule) = part.extra.get("sabre") else {
            continue;
        };
        let rule = rule.as_table()?;
        let mut unchanged = false;
        for value in rule.get("unchanged_by")?.as_array()? {
            unchanged |= value.as_integer()? == weapon;
        }
        let held = rule.get("weapon")?.as_integer()? == weapon;
        let sabre = sabres.entry(name.as_str().into()).or_insert_with(|| {
            Map::from([
                ("size".into(), 0_f32.into()),
                ("aim".into(), 0_f32.into()),
                ("length".into(), 1_f32.into()),
            ])
            .into()
        });
        let mut sabre = sabre.as_map_mut().ok()?;
        let mut size = sabre.get("size")?.as_float().ok()?;
        let mut aim = sabre.get("aim")?.as_float().ok()?;
        if !unchanged {
            if !held || equipment & rule.get("hand")?.as_integer()? == 0 {
                aim = 0.;
            } else if difference(size, 1.) < -f32::EPSILON {
                aim = scalar(rule.get("aim")?)?;
            }
        }
        let length = if held
            && let Some(mask) = rule.get("long")
            && equipment & mask.as_integer()? != 0
        {
            scalar(rule.get("length")?)?
        } else {
            1.
        };
        size += (aim - size) * scalar(rule.get("share")?)?;
        if difference(size, scalar(rule.get("large")?)?) > -f32::EPSILON && difference(aim, 1.) > f32::EPSILON
        {
            aim = 1.;
        }
        *sabre.get_mut("size")? = size.into();
        *sabre.get_mut("aim")? = aim.into();
        *sabre.get_mut("length")? = length.into();
        changes.push((
            name,
            PartChange {
                size: Some(Vec3::new(size, size, size * length)),
                ..Default::default()
            },
        ));
    }
    // The second assignment draws every entry in memory, including any
    // custom entries not described by the current form.
    if changes.len() != sabres.len() {
        return None;
    }
    commit(s, changes);
    s.remember("sabres", sabres.into());
    Some(())
}

pub(super) fn spring(s: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    apply(
        s,
        borg,
        |p| p.extra.contains_key("spring"),
        |s, part, previous| {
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
        },
    )
}

pub(super) fn turn(s: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    apply(
        s,
        borg,
        |p| !p.extra.is_empty(),
        |s, part, previous| {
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
        },
    )
}

// A launcher shakes when the last round reloads. Attacks hide the angle
// and pause its decay, even when the reload finishes during the attack.
pub(super) fn settle(s: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    let rule = borg.extra.get("settling")?.as_table()?;
    let joint = usize::try_from(rule.get("joint")?.as_integer()?).ok()?;
    let unit = s.unit();
    let ammo = unit.ammunition.get(rule.get("shot")?.as_str()?)?;
    let short = ammo.count < ammo.definition.maximum;
    let attacks = super::attacking(unit);
    let mut shaking = s.memory().get("shaking")?.as_map_ref().ok()?.clone();
    if shaking.get("is_short")?.as_bool().ok()? && !short {
        for key in ["height", "wave"] {
            *shaking.get_mut(key)? = scalar(rule.get(key)?)?.into();
        }
    }
    *shaking.get_mut("is_short")? = short.into();
    *shaking.get_mut("attacks")? = attacks.into();
    let mut angle = 0.;
    if !attacks {
        let height = shaking.get("height")?.as_float().ok()?;
        let wave = shaking.get("wave")?.as_float().ok()?;
        angle = height * libm::sinf(wave.to_radians());
        *shaking.get_mut("angle")? = angle.into();
        *shaking.get_mut("height")? = (height * (1. - scalar(rule.get("height_loss")?)? * unit.tempo)).into();
        *shaking.get_mut("wave")? = (wave * (1. - scalar(rule.get("wave_loss")?)? * unit.tempo)).into();
    }
    s.remember("shaking", shaking.into());
    s.unit_mut().joint_angles.insert(joint, Vec3::new(angle, 0., 0.));
    Some(())
}

// Tank tracks read only the measured stride along their own axis. Avoid
// building a Rhai map of every joint's three components each tick. Wheels
// with alternate attachments and the knockdown cycle stay scripted.
pub(super) fn treads(s: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    if s.unit().body.stance == "down" {
        return None;
    }
    apply(
        s,
        borg,
        |p| p.extra.contains_key("rolling"),
        |s, part, _| {
            let rule = part.extra.get("rolling")?.as_table()?;
            if rule.contains_key("turn") || rule.contains_key("airborne_way") {
                return None;
            }
            let unit = s.unit();
            let joint = match rule.get("joint") {
                Some(n) => usize::try_from(n.as_integer()?).ok()?,
                None => part.joint,
            };
            let covered = match unit.measured.get(&joint) {
                Some(measured) => {
                    let axis = usize::try_from(rule.get("axis")?.as_integer()?).ok()?;
                    measured.stride.to_array().get(axis)? * scalar(rule.get("share")?)?
                }
                None => 0.,
            };
            let walks = matches!(unit.layer().role.as_str(), "walk" | "run");
            let dashes = unit.body.stance == "stepping";
            let pace = if unit.body.stance == "hurt" && !unit.grounded {
                scalar(rule.get("thrown")?)?
            } else if unit.grounded && !walks && !dashes
                || difference(scalar(rule.get("least")?)?, covered.abs()) > f32::EPSILON
            {
                0.
            } else if !unit.grounded
                && let Some(value) = rule.get("airborne")
            {
                scalar(value)?
            } else {
                let faster = if dashes || !unit.grounded {
                    scalar(rule.get("faster")?)?
                } else {
                    1.
                };
                let limit = scalar(rule.get("greatest")?)?;
                covered.min(limit).max(-limit) * faster
            };
            Some(PartChange {
                pace: Some(pace),
                ..Default::default()
            })
        },
    )?;
    s.remember("lying_ticks", 0_f32.into());
    Some(())
}

pub(super) fn sway(s: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    let unit = s.unit();
    let walking = matches!(unit.layer().role.as_str(), "walk" | "run");
    let mut sways = s.memory().get("sways")?.as_map_ref().ok()?.clone();
    let mut changes = SmallVec::<[(&String, PartChange); 6]>::new();
    for (key, entries) in &mut sways {
        let (name, part) = borg.parts.get_key_value(key.as_str())?;
        let rules = part.extra.get("sways")?.as_array()?;
        let mut states = entries.as_array_mut().ok()?;
        if rules.len() != states.len() {
            return None;
        }
        let mut rotation = part.rotation;
        for (rule, state) in rules.iter().zip(states.iter_mut()) {
            let rule = rule.as_table()?;
            let mut state = state.as_map_mut().ok()?;
            let legs = rule.get("walks")?.as_bool()?;
            let mut turn = state.get("turn")?.as_float().ok()?;
            if !legs || walking {
                turn += state.get("speed")?.as_float().ok()? * unit.tempo;
                let limit = scalar(rule.get("limit")?)?;
                if difference(turn.abs(), limit) > f32::EPSILON {
                    let speed = scalar(rule.get("speed")?)?;
                    turn = if turn > f32::EPSILON { limit } else { -limit };
                    *state.get_mut("speed")? = if turn > f32::EPSILON { -speed } else { speed }.into();
                }
            }
            // Airborne legs straighten after the turn check, retaining the
            // direction of the next step. Feelers keep moving in the air.
            if legs && !unit.grounded {
                turn = 0.;
            }
            *state.get_mut("turn")? = turn.into();
            let axis = usize::try_from(rule.get("axis")?.as_integer()?).ok()?;
            *rotation.get_mut(axis)? += turn * scalar(rule.get("side")?)?;
        }
        changes.push((
            name,
            PartChange {
                rotation: Some(rotation.into()),
                ..Default::default()
            },
        ));
    }
    s.remember("sways", sways.into());
    commit(s, changes);
    Some(())
}

pub(super) fn glide(s: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    apply(
        s,
        borg,
        |p| p.extra.contains_key("glides"),
        |s, part, previous| {
            let rule = part.extra.get("glides")?.as_table()?;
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
            if let Some(sizes) = rule.get("sizes") {
                // The top returns to full size when the weapon changes. If
                // several entries match, the last one wins.
                change.size = Some(Vec3::ONE);
                for entry in sizes.as_array()? {
                    let weapons = entry.get("weapons")?.as_array()?;
                    if weapons
                        .iter()
                        .any(|w| w.as_integer() == Some(i64::from(seq.weapon)))
                    {
                        let [x, y, z] = entry.get("size")?.as_array()?.as_slice() else {
                            return None;
                        };
                        change.size = Some(Vec3::new(scalar(x)?, scalar(y)?, scalar(z)?));
                    }
                }
            }
            Some(change)
        },
    )
}

pub(super) fn weapons(s: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    let drawn = |p: &PartDefinition| !p.places.is_empty() || p.extra.contains_key("turns");
    apply(s, borg, drawn, |s, part, previous| {
        let layer = s.unit().layer();
        let weapon = layer.sequence.weapon;
        // The last matching place wins, as in the ordered Rhai map.
        let other = part.places.values().rev().find(|place| {
            let weapons = if layer.animation.is_mirrored {
                place.mirrored_weapons.as_ref().unwrap_or(&place.weapons)
            } else {
                &place.weapons
            };
            weapons.contains(&weapon)
        });
        let mut rotation = other.map_or(part.rotation, |p| p.rotation);
        if (part.places.is_empty() || other.is_some())
            && let Some(turns) = part.extra.get("turns")
        {
            let turns = turns.as_table()?;
            let index = |key: &str| usize::try_from(turns.get(key)?.as_integer()?).ok();
            let number = if turns.get("led_by").and_then(toml::Value::as_str) == Some("weapon") {
                weapon
            } else {
                layer.sequence.equipment
            } as usize;
            if number >= index("first")? {
                let row = number.checked_mul(index("width")?)?;
                let rows = turns.get("rows")?.as_array()?;
                let read = |key: &str| scalar(rows.get(row.checked_add(index(key)?)?)?);
                let mut goal = read("angle")?;
                if let Some(reversed) = turns.get("is_reversed")
                    && reversed.as_bool()?
                {
                    goal = -goal;
                }
                let axis = index("axis")?;
                let mut angle = *part.rotation.get(axis)?;
                if let Some(change) = previous {
                    angle = change.rotation?[axis];
                }
                rotation[axis] = Heading::from_degrees(angle)
                    .approached(Heading::from_degrees(goal), read("step")?)
                    .degrees();
            }
        }
        Some(PartChange {
            joint: Some(other.map_or(part.joint, |p| p.joint)),
            translation: Some(other.map_or(part.translation, |p| p.translation).into()),
            rotation: Some(rotation.into()),
            ..Default::default()
        })
    })
}

// While there are blades left, the ring is stationary or turns by one
// place. The reload and spring animation still use the script.
pub(super) fn ring(s: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    let rule = borg.extra.get("ring")?.as_table()?;
    let unit = s.unit();
    let supply = unit.ammunition.get(rule.get("ammunition")?.as_str()?)?;
    let count = INT::from(supply.count);
    let used = INT::from(supply.definition.maximum) - count;
    if count == 0 {
        return None;
    }
    let mut ring = s.memory().get("ring")?.as_map_ref().ok()?.clone();
    if ring.get("shown")?.as_int().ok()? == 0 || ring.get("comes_back")?.as_bool().ok()? {
        return None;
    }
    let mut angle = ring.get("angle")?.as_float().ok()?;
    match ring.get("moves")?.clone().into_immutable_string().ok()?.as_str() {
        "" => (),
        "turns" => {
            let mut step = rule.get("turning")?.as_integer()? as f32 * unit.tempo;
            let turned = ring.get("turned")?.as_float().ok()? + step;
            let place = rule.get("place")?.as_integer()? as f32;
            if difference(turned, place) > f32::EPSILON {
                *ring.get_mut("moves")? = "".into();
                step -= turned - place;
            }
            angle -= step;
            *ring.get_mut("turned")? = turned.into();
            *ring.get_mut("angle")? = angle.into();
        }
        _ => return None,
    }
    if ring.get("shown")?.as_int().ok()? != count {
        *ring.get_mut("shown")? = count.into();
        *ring.get_mut("moves")? = "turns".into();
        *ring.get_mut("turned")? = 0_f32.into();
    }
    let seq = &unit.layer().sequence;
    let hands = rule.get("hands")?.as_array()?;
    let mut step = if used != ring.get("used")?.as_int().ok()? || seq.weapon == 0 && seq.equipment == 0 {
        0
    } else {
        usize::try_from(ring.get("step")?.as_int().ok()?).ok()?
    };
    while let Some(hand) = hands.get(step) {
        if hand.get("weapon")?.as_integer()? != INT::from(seq.weapon)
            || hand.get("equipment")?.as_integer()? != INT::from(seq.equipment)
        {
            break;
        }
        step += 1;
    }
    let hand = if step == 0 {
        None
    } else {
        Some(hands.get(step - 1)?.get("joint")?.as_integer()?)
    };
    *ring.get_mut("hand")? = hand.map_or(Dynamic::UNIT, Dynamic::from_int);
    *ring.get_mut("step")? = INT::try_from(step).ok()?.into();
    *ring.get_mut("used")? = used.into();
    let size = Vec3::new(1., 1., ring.get("length")?.as_float().ok()?);
    let rotation = Vec3::new(0., 0., angle * 360. / 65536.);
    let mut changes = SmallVec::<[(&String, PartChange); 8]>::new();
    for (i, blade) in rule.get("blades")?.as_array()?.iter().enumerate() {
        let (name, _) = borg.parts.get_key_value(blade.as_str()?)?;
        let index = INT::try_from(i).ok()?;
        let mut change = PartChange::default();
        if index < used {
            change.size = Some(Vec3::ZERO);
        } else if index == used
            && let Some(joint) = hand.filter(|&j| j >= 0)
        {
            change.joint = Some(usize::try_from(joint).ok()?);
            change.translation = Some(Vec3::ZERO);
            change.rotation = Some(Vec3::ZERO);
            change.size = Some(size);
        } else {
            change.joint_rotation = Some(rotation);
            change.size = Some(size);
        }
        changes.push((name, change));
    }
    s.remember("ring", Dynamic::from_map(ring));
    commit(s, changes);
    Some(())
}

pub(super) fn returns(s: &mut UnitScope, borg: &BorgDefinition) -> Option<()> {
    let mut springs = s.memory().get("springs")?.as_map_ref().ok()?.clone();
    let mut changes = SmallVec::<[(&String, PartChange); 4]>::new();
    for (name, part) in &borg.parts {
        let Some(rule) = part.extra.get("springs_back") else {
            continue;
        };
        let rule = rule.as_table()?;
        let entry = springs.entry(name.as_str().into()).or_insert_with(|| {
            Dynamic::from_map(Map::from([
                ("aim".into(), 1_f32.into()),
                ("size".into(), 1_f32.into()),
                ("turn".into(), 0_f32.into()),
            ]))
        });
        let mut spring = entry.as_map_mut().ok()?;
        let away = if let Some(away) = rule.get("away") {
            s.unit()
                .layer()
                .role
                .as_str()
                .contains(away.get("role")?.as_str()?)
                && s.memory()
                    .get("stage")?
                    .as_map_ref()
                    .ok()?
                    .get("name")?
                    .as_immutable_string_ref()
                    .ok()?
                    .as_str()
                    == away.get("stage")?.as_str()?
        } else {
            false
        };
        let mut aim = spring.get("aim")?.as_float().ok()?;
        let mut size = spring.get("size")?.as_float().ok()?;
        let mut turn = spring.get("turn")?.as_float().ok()?;
        if away || s.unit().missing_parts().any(|missing| missing == name) {
            size = 0.;
        } else {
            size += (aim - size) * scalar(rule.get("share")?)?;
        }
        if difference(size, 1.) < -f32::EPSILON {
            aim = scalar(rule.get("aim")?)?;
        }
        if let Some(whole) = rule.get("whole")
            && difference(aim, 1.).abs() <= f32::EPSILON
            && difference(size, scalar(whole)?) < -f32::EPSILON
        {
            size = 1.;
        }
        if difference(size, scalar(rule.get("large")?)?) > -f32::EPSILON {
            aim = 1.;
        }
        if let Some(spin) = rule.get("spin") {
            turn = if difference(size, 1.).abs() <= f32::EPSILON || size.abs() <= f32::EPSILON {
                0.
            } else {
                turn + scalar(spin)?
            };
        }
        *spring.get_mut("aim")? = aim.into();
        *spring.get_mut("size")? = size.into();
        *spring.get_mut("turn")? = turn.into();
        let mut change = s.unit().part_changes.get(name).copied().unwrap_or_default();
        change.size = Some(Vec3::splat(size));
        if turn.abs() > f32::EPSILON {
            let [x, y, z] = part.rotation;
            change.rotation = Some(Vec3::new(x, y, z + turn));
        }
        changes.push((name, change));
    }
    if springs.len() != changes.len() {
        return None;
    }
    s.remember("springs", Dynamic::from_map(springs));
    commit(s, changes);
    Some(())
}
