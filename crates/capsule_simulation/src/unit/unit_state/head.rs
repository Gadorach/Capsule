use capsule_content::definition::JointRules;
use capsule_content::definition::borg::BorgDefinition;
use glam::{Vec2, Vec3};

use super::UnitState;
use crate::angle::Heading;
use crate::unit::{ArrivalState, UnitPose};

impl UnitState {
    /// Turns its head to the target for the next tick, `pose` being where the joints are.
    ///
    /// The head stays as it is while the unit arrives, and while its legs play a clip that holds it.
    pub(crate) fn turn_head(&mut self, borg: &BorgDefinition, rules: &JointRules, pose: &UnitPose) {
        let look = borg.aim.head.as_ref();
        let Some((head, look)) = head_joint(borg).zip(look) else {
            return;
        };
        let arrives = |arrival: &ArrivalState| !arrival.is_change();
        if self.arrival.as_ref().is_some_and(arrives) || self.legs_animation().holds_head() {
            return;
        }
        let turn = self.gun_turns.get(&head).copied().unwrap_or_default();
        let target = self
            .known_target()
            .filter(|target| self.turn_to(target.point).abs() < rules.head.farthest)
            .filter(|_| !self.is_in(&rules.reset_in));
        let turn = match target {
            Some(target) => turn.looking_at(target.point, head, look, rules.head.share, pose),
            None => turn.reduced(rules.head.kept),
        };
        if turn.is_over() {
            self.gun_turns.remove(&head);
        } else {
            self.gun_turns.insert(head, turn);
        }
    }

    /// The turn from the way it faces to a point, in degrees.
    fn turn_to(&self, point: Vec3) -> f32 {
        let way = point - self.position;
        self.facing.turn_to(Heading::of(Vec2::new(way.x, way.z)))
    }
}

/// The joint of the head of a borg, when it turns to the targets.
pub(super) fn head_joint(borg: &BorgDefinition) -> Option<usize> {
    borg.body.head_joint.filter(|_| borg.aim.head.is_some())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use capsule_content::definition::HeadRules;
    use capsule_content::definition::borg::ClipDefinition;
    use capsule_content::definition::borg::combat::{HeadLook, HeadSweep};
    use capsule_model::animation::AnimationClip;

    use super::*;
    use crate::unit::still_borg::STILL_BORG;
    use crate::unit::{GunTurn, ProfileClip, Struck, Target, UnitId};

    const HEAD: usize = 12;
    const TOLERANCE: f32 = 1e-3;

    fn borg() -> BorgDefinition {
        let mut borg: BorgDefinition = toml::from_str(STILL_BORG).expect("a valid borg");
        borg.body.head_joint = Some(HEAD);
        borg.aim.head = Some(HeadLook {
            holder: 3,
            yaw: HeadSweep {
                seen: [-90.0, 90.0],
                turned: [-60.0, 80.0],
            },
            pitch: HeadSweep {
                seen: [-45.0, 45.0],
                turned: [-45.0, 10.0],
            },
        });
        borg
    }

    fn rules() -> JointRules {
        JointRules {
            held_in: Vec::new(),
            reset_in: vec!["hurt".to_owned()],
            head: HeadRules {
                share: 0.5,
                kept: 0.75,
                farthest: 100.0,
            },
        }
    }

    /// A unit at the origin that faces Z and aims at a point.
    fn unit(point: Vec3) -> UnitState {
        let unit = UnitId::new(1);
        UnitState {
            target: Some(Target {
                what: Struck::Unit(unit),
                unit,
                point,
                origin: Vec3::ZERO,
                is_ally: false,
                feet: point,
                height: 0.0,
            }),
            ..UnitState::default()
        }
    }

    fn turned(yaw: f32) -> GunTurn {
        GunTurn {
            yaw,
            ..GunTurn::default()
        }
    }

    /// The turns of the head to the left and downwards, a tick later.
    fn turn(unit: &mut UnitState) -> (f32, f32) {
        unit.turn_head(&borg(), &rules(), &UnitPose::default());
        let turn = unit.gun_turns.get(&HEAD).copied().unwrap_or_default();
        (turn.yaw, turn.pitch)
    }

    fn assert_turn(found: (f32, f32), expected: (f32, f32)) {
        let gap = (found.0 - expected.0).abs().max((found.1 - expected.1).abs());
        assert!(gap < TOLERANCE, "{found:?} instead of {expected:?}");
    }

    #[test]
    fn a_head_turns_by_a_share_of_its_way_within_the_limits_of_each_side() {
        assert_turn(turn(&mut unit(Vec3::X)), (40.0, 0.0));
        assert_turn(turn(&mut unit(Vec3::NEG_X)), (-30.0, 0.0));
        assert_turn(turn(&mut unit(Vec3::new(0.0, 100.0, 1.0))), (0.0, -22.5));
        assert_turn(turn(&mut unit(Vec3::new(0.0, -100.0, 1.0))), (0.0, 5.0));
        assert_turn(turn(&mut unit(Vec3::new(1.0, 0.0, 1.0))), (20.0, 0.0));
    }

    #[test]
    fn a_head_comes_back_without_target_or_when_it_is_behind() {
        for mut unit in [UnitState::default(), unit(Vec3::NEG_Z)] {
            unit.gun_turns.insert(HEAD, turned(40.0));
            assert_turn(turn(&mut unit), (30.0, 0.0));
        }
    }

    #[test]
    fn a_head_stays_as_it_is_while_a_clip_holds_it() {
        let definition: ClipDefinition = toml::from_str("holds_head = true").expect("a clip");
        let clip = ProfileClip {
            definition,
            animation: Arc::new(AnimationClip {
                length: 1.0,
                tracks: BTreeMap::new(),
            }),
            turned: None,
        };
        let mut unit = unit(Vec3::X);
        unit.gun_turns.insert(HEAD, turned(-15.0));
        unit.body.animation.start("boost".into(), &clip);
        assert_turn(turn(&mut unit), (-15.0, 0.0));
    }

    #[test]
    fn a_hit_puts_a_head_back_at_once_and_nothing_else_does() {
        let mut unit = unit(Vec3::X);
        unit.gun_turns.insert(HEAD, turned(40.0));
        let pose = UnitPose::default();
        unit.turn_guns(&borg(), &rules(), &pose);
        assert_eq!(unit.gun_turns.get(&HEAD), Some(&turned(40.0)));
        unit.body.stance = "hurt".into();
        unit.turn_guns(&borg(), &rules(), &pose);
        assert_eq!(unit.gun_turns.get(&HEAD), None);
        assert_turn(turn(&mut unit), (0.0, 0.0));
    }

    #[test]
    fn a_head_without_limits_only_follows_the_clips() {
        let mut borg = borg();
        borg.aim.head = None;
        let mut unit = unit(Vec3::X);
        unit.turn_head(&borg, &rules(), &UnitPose::default());
        assert!(unit.gun_turns.is_empty());
    }
}
