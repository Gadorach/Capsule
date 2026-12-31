use std::borrow::Cow;
use std::collections::BTreeMap;

use capsule_content::definition::JointRules;
use capsule_content::definition::borg::BorgDefinition;
use capsule_content::definition::borg::combat::{AimedJoint, GunDefinition, GunZone};
use glam::Vec3;
use rhai::ImmutableString;

use super::UnitState;
use super::head::head_joint;
use crate::angle::lob_angle;
use crate::unit::{GunTurn, UnitPose, UnitProfile};

impl UnitState {
    /// Turns the gun an action uses to the target, `pose` being where the joints are, and brings back the free ones.
    ///
    /// The head turns apart from them, unless it holds the gun: only a hit puts it back here.
    pub(crate) fn turn_guns(&mut self, borg: &BorgDefinition, rules: &JointRules, pose: &UnitPose) {
        let target = self.known_target().map(|target| target.point);
        self.nearest_gun = nearest_gun(&borg.guns, pose, target).unwrap_or_default();
        self.covering_guns = covering_guns(&borg.guns, pose, self.aim_point);
        let gun = self
            .layers()
            .map(|layer| &layer.gun)
            .find(|gun| !gun.name.is_empty());
        let is_held = gun.is_some_and(|gun| gun.is_held);
        let used = gun.and_then(|gun| borg.guns.get(gun.name.as_str()));
        let used = used.map_or(&[][..], |gun| &gun.joints);
        let mut is_aimed = true;
        let head = head_joint(borg).filter(|_| !self.is_in(&rules.reset_in));
        let head = head.and_then(|head| Some((head, *self.gun_turns.get(&head)?)));
        let mut turns = BTreeMap::from_iter(head);
        for (slot, joint) in joints(&borg.guns) {
            let joint = joint.as_ref();
            let turn = self.gun_turns.get(&slot).copied().unwrap_or_default();
            let used = used.iter().find(|joint| joint.joint == slot);
            let turn = match used {
                Some(_) if is_held => turn,
                Some(joint) => {
                    let start = self.last_aims.get(&slot).copied().unwrap_or(turn);
                    let (turn, is_there) = aimed(start, joint, borg, target, pose);
                    is_aimed &= is_there || joint.is_secondary;
                    if joint.is_remembered {
                        self.last_aims.insert(slot, turn);
                    }
                    turn
                }
                None if head_joint(borg) == Some(slot) => continue,
                None => self.freed(turn, joint, rules),
            };
            if turn.is_over() {
                turns.remove(&slot);
                continue;
            }
            turns.insert(slot, turn);
            turns.extend(following(used.unwrap_or(joint), turn));
        }
        self.gun_turns = turns;
        let mut guns = self.layers_mut().map(|layer| &mut layer.gun);
        if let Some(gun) = guns.find(|gun| !gun.name.is_empty() && !gun.is_held) {
            gun.is_aimed = is_aimed;
        }
    }

    /// Raises at once the guns that what leaves at this tick is shot with.
    pub(crate) fn raise_guns(&mut self, profile: &UnitProfile) {
        let borg = &profile.borg;
        let is_raised = |gun: &&GunDefinition| {
            let raised = gun.raised.as_ref();
            raised.is_some_and(|raised| {
                (raised.in_air || self.grounded)
                    && self
                        .shots
                        .iter()
                        .any(|shot| raised.by.iter().any(|name| shot.name == name.as_str()))
            })
        };
        let raised: Vec<_> = borg
            .guns
            .values()
            .filter(is_raised)
            .flat_map(|gun| &gun.joints)
            .collect();
        if raised.is_empty() {
            return;
        }
        let slots = raised
            .iter()
            .flat_map(|joint| [Some(joint.joint), joint.mirrored]);
        for slot in slots.flatten() {
            self.gun_turns.remove(&slot);
        }
        let Some(target) = self.target.map(|target| target.point) else {
            return;
        };
        let pose = UnitPose::new(profile, self);
        let is_mirrored = self.acting_layer().animation.is_mirrored;
        for joint in raised {
            let other = joint.on_other_side().filter(|_| is_mirrored);
            let joint = other.as_ref().unwrap_or(joint);
            let (turn, _) = aimed(GunTurn::default(), joint, borg, Some(target), &pose);
            self.gun_turns.insert(joint.joint, turn);
            self.gun_turns.extend(following(joint, turn));
        }
    }

    /// The turn a tick later of a joint that nothing uses.
    fn freed(&self, turn: GunTurn, joint: &AimedJoint, rules: &JointRules) -> GunTurn {
        let turn = if joint.is_reset && self.is_in(&rules.reset_in) {
            GunTurn::default()
        } else if self.is_in(&rules.held_in) {
            let shares = joint
                .kept_in
                .iter()
                .filter(|&(stance, _)| self.is_in(std::slice::from_ref(stance)));
            turn.reduced(shares.map(|(_, &share)| share).product())
        } else {
            turn.reduced(joint.kept_turn)
        };
        let rest = joint.rest.as_ref().filter(|rest| !self.is_in(&rest.held_in));
        rest.map_or(turn, |rest| turn.rested(rest))
    }
}

/// The joints that turn, by slot.
fn joints(guns: &BTreeMap<String, GunDefinition>) -> BTreeMap<usize, Cow<'_, AimedJoint>> {
    let joints = guns.values().flat_map(|gun| &gun.joints);
    joints
        .flat_map(|joint| [Some(Cow::Borrowed(joint)), joint.on_other_side().map(Cow::Owned)])
        .flatten()
        .map(|joint| (joint.joint, joint))
        .collect()
}

/// The turns of the joints that turn when another one does.
fn following(joint: &AimedJoint, turn: GunTurn) -> impl Iterator<Item = (usize, GunTurn)> {
    let turn = turn.reduced(joint.followers_share);
    joint.followers.iter().map(move |&follower| (follower, turn))
}

/// The turn a tick later of a joint that aims, and whether it cannot get closer to the target.
fn aimed(
    turn: GunTurn,
    joint: &AimedJoint,
    borg: &BorgDefinition,
    target: Option<Vec3>,
    pose: &UnitPose,
) -> (GunTurn, bool) {
    if let Some(lift) = &joint.lift {
        let angle = lift.projectile.as_ref().map_or(-joint.pitch[0], |projectile| {
            lob_angle_of(borg, projectile, target, pose).to_degrees()
        });
        return turn.lifted(angle, joint, lift, pose);
    }
    match target {
        Some(target) => turn.towards(target, joint, pose),
        None => (turn.without_target(), true),
    }
}

/// Angle above the ground at which a projectile of a borg comes down on the target, in radians.
fn lob_angle_of(borg: &BorgDefinition, projectile: &str, target: Option<Vec3>, pose: &UnitPose) -> f32 {
    let angle = || {
        let shot = borg.projectiles.get(projectile)?;
        let origin = pose.muzzle(borg, shot).transform_point3(shot.offset.into());
        Some(lob_angle(shot.lob.as_ref()?, shot.speed, target? - origin))
    };
    angle().unwrap_or_default()
}

/// The gun whose muzzle is the closest to the target, or the first one without target.
///
/// The guns that shoot nothing by themselves do not count.
fn nearest_gun(
    guns: &BTreeMap<String, GunDefinition>,
    pose: &UnitPose,
    target: Option<Vec3>,
) -> Option<ImmutableString> {
    let distance = |gun: &GunDefinition| {
        let muzzle = gun.joints.last().map(|joint| joint.joint);
        let muzzle = Vec3::from(pose.joint(muzzle).translation);
        target.map_or(0.0, |target| target.distance_squared(muzzle))
    };
    let nearest = guns
        .iter()
        .filter(|(_, gun)| gun.shot.is_some())
        .min_by(|(_, first), (_, second)| distance(first).total_cmp(&distance(second)));
    nearest.map(|(name, _)| name.as_str().into())
}

/// The guns that cover a place.
fn covering_guns(
    guns: &BTreeMap<String, GunDefinition>,
    pose: &UnitPose,
    place: Vec3,
) -> Vec<ImmutableString> {
    let covers = |zone: &GunZone| {
        let frame = pose.joint(Some(zone.joint)).inverse();
        zone.holds(frame.transform_point3(place).to_array())
    };
    let covering = guns.iter().filter(|(_, gun)| gun.covers.iter().any(covers));
    covering.map(|(name, _)| name.as_str().into()).collect()
}
