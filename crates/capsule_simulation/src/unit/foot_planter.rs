use capsule_content::definition::PlantingRules;
use capsule_content::definition::borg::{BorgDefinition, FootPlanting, LegDefinition, PlantedFeet};
use capsule_model::skeleton::BodyPose;
use glam::{Affine3A, Vec3};

use super::UnitState;
use super::foot_search::FootSearch;
use super::planted_foot::PlantedFoot;
use crate::arena::Arena;

/// Puts the feet of a unit on the ground, as the clip its legs play wants.
pub(crate) struct FootPlanter<'a> {
    pub(crate) arena: &'a Arena,
    pub(crate) rules: PlantingRules,
    /// How high its feet were a tick ago.
    pub(crate) last_feet: f32,
    /// How much higher its hips were a tick ago than where the clip put them, in the size of the model.
    pub(crate) last_rise: f32,
    /// Whether a hit stops the unit, whose hips stay where they are.
    pub(crate) is_stopped: bool,
}

impl FootPlanter<'_> {
    /// Moves the hips and bends the legs, and gives how much higher the hips are than where the clip puts them.
    pub(crate) fn plant(&self, borg: &BorgDefinition, state: &UnitState, joints: &mut BodyPose) -> f32 {
        let placement = state.placement();
        let is_seen = placement.matrix3.determinant() > 0.0;
        let Some(feet) = borg.feet.as_ref().filter(|_| is_seen) else {
            return 0.0;
        };
        let body = borg.body.of_size(placement.matrix3.y_axis.length());
        let search = FootSearch {
            arena: self.arena,
            state,
            thickness: body.ankle_height,
            last_feet: self.last_feet,
            highest: 0.0,
            descent: 0.0,
        };
        let planting = state.legs_animation().planting();
        let (rise, planted) = match planting {
            FootPlanting::Follow(planted) => {
                let search = FootSearch {
                    highest: planted.reach * body.scale,
                    descent: body.step_height,
                    ..search
                };
                let planted = held_feet(&feet.legs, planted, &search, joints, &placement);
                let rises = planted.iter().map(|foot| foot.rise);
                let lowest = rises.min_by(f32::total_cmp).unwrap_or_default() / body.scale;
                let rise = self.last_rise + (lowest - self.last_rise) * self.rules.follow;
                (rise, planted)
            }
            FootPlanting::Lift(planted) => {
                let search = FootSearch {
                    highest: planted.reach,
                    ..search
                };
                let planted = held_feet(&feet.legs, planted, &search, joints, &placement);
                (self.last_rise * self.rules.kept, planted)
            }
            FootPlanting::Release | FootPlanting::Drop => (self.last_rise * self.rules.kept, Vec::new()),
        };
        let rise = if self.is_stopped { self.last_rise } else { rise };
        if *planting != FootPlanting::Drop {
            joints.shift(feet.hip_joint, Vec3::Y * rise);
        }
        let to_model = placement.inverse();
        for foot in planted {
            joints.reach(
                foot.leg,
                to_model.transform_point3(foot.place),
                self.rules.longest,
            );
            if let Some(up) = foot.up {
                joints.stand(foot.leg.end, to_model.transform_vector3(up));
            }
        }
        rise
    }
}

/// The feet of some legs that the ground holds.
fn held_feet(
    legs: &[LegDefinition],
    planted: &PlantedFeet,
    search: &FootSearch,
    joints: &BodyPose,
    placement: &Affine3A,
) -> Vec<PlantedFoot> {
    let legs = legs.iter().enumerate();
    let legs = legs.filter(|(position, _)| !planted.free.contains(position));
    legs.filter_map(|(position, leg)| {
        let place = placement.transform_point3a(joints.in_slot(leg.foot)?.translation);
        let ground = search.holder(place.into())?;
        let rise = ground.height + search.thickness - place.y;
        Some(PlantedFoot {
            leg: leg.limb(),
            place: Vec3::from(place) + Vec3::Y * rise,
            rise,
            up: (!planted.stiff.contains(&position)).then_some(ground.normal),
        })
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use capsule_content::definition::borg::{ClipDefinition, FeetDefinition};
    use capsule_model::animation::AnimationClip;
    use capsule_model::skeleton::{Joint, PoseRequest, Skeleton};

    use super::*;
    use crate::arena::test_arena::slope;
    use crate::unit::ProfileClip;
    use crate::unit::still_borg::STILL_BORG;

    const RULES: PlantingRules = PlantingRules {
        follow: 0.25,
        kept: 0.8,
        longest: 0.999,
    };
    const HIPS: usize = 1;
    const FEET: [usize; 2] = [4, 7];
    const THICKNESS: f32 = 5.0;
    /// Height of the hips over a flat ground.
    const HEIGHT: f32 = 75.0;

    /// A body that stands upright, a leg on each side of its place.
    fn skeleton() -> Skeleton {
        let joint = |parent: Option<usize>, translation| Joint {
            parent,
            part: 0,
            translation,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            inverse_bind: Affine3A::IDENTITY,
        };
        let leg = |thigh: usize, side: f32| {
            [
                joint(Some(HIPS), Vec3::X * side),
                joint(Some(thigh), Vec3::Y * -40.0),
                joint(Some(thigh + 1), Vec3::Y * -30.0),
            ]
        };
        let body = [joint(None, Vec3::ZERO), joint(Some(0), Vec3::Y * HEIGHT)];
        let joints: Vec<_> = body
            .into_iter()
            .chain(leg(2, 10.0))
            .chain(leg(5, -10.0))
            .collect();
        Skeleton {
            slots: (0..joints.len()).collect(),
            joints,
        }
    }

    fn borg() -> BorgDefinition {
        let mut borg: BorgDefinition = toml::from_str(STILL_BORG).expect("a valid borg");
        borg.body.step_height = 40.0;
        borg.body.ankle_height = THICKNESS;
        borg.feet = Some(FeetDefinition {
            legs: FEET
                .map(|foot| LegDefinition {
                    thigh: foot - 2,
                    knee: foot - 1,
                    foot,
                })
                .to_vec(),
            hip_joint: HIPS,
            lands: true,
        });
        borg
    }

    /// A unit whose clip meets the ground in a way.
    fn unit(planting: FootPlanting) -> UnitState {
        let definition: ClipDefinition = toml::from_str("").expect("a clip");
        let clip = ProfileClip {
            definition: ClipDefinition {
                planting,
                ..definition
            },
            animation: Arc::new(AnimationClip {
                length: 1.0,
                tracks: BTreeMap::new(),
            }),
            turned: None,
        };
        let mut unit = UnitState {
            size: 1.0,
            ..UnitState::default()
        };
        unit.body.animation.start("stand".into(), &clip);
        unit
    }

    fn follow() -> FootPlanting {
        FootPlanting::Follow(PlantedFeet {
            reach: 10.0,
            free: Vec::new(),
            stiff: Vec::new(),
        })
    }

    /// How high the hips have risen after some ticks on a ground that goes up by half of the way to X, and the joints.
    fn planted<'a>(skeleton: &'a Skeleton, unit: &UnitState, first: f32, ticks: u32) -> (f32, BodyPose<'a>) {
        let arena = slope(0.5, 0.0);
        let request = PoseRequest {
            skeleton,
            layers: &[],
            attachments: &[],
            turns: &[],
            sizes: &[],
            shifts: &[],
            moves_root: false,
        };
        let mut rise = first;
        let mut joints = BodyPose::new(&request);
        for _ in 0..ticks {
            joints = BodyPose::new(&request);
            let planter = FootPlanter {
                arena: &arena,
                rules: RULES,
                last_feet: 0.0,
                last_rise: rise,
                is_stopped: false,
            };
            rise = planter.plant(&borg(), unit, &mut joints);
        }
        (rise, joints)
    }

    fn height(joints: &BodyPose, slot: usize) -> f32 {
        joints.in_slot(slot).expect("a joint").translation.y
    }

    #[test]
    fn the_hips_go_down_little_by_little_for_the_lowest_foot() {
        let skeleton = skeleton();
        let unit = unit(follow());
        let (rise, joints) = planted(&skeleton, &unit, 0.0, 1);
        assert!((rise + 1.25).abs() < 1e-3, "{rise}");
        assert!((height(&joints, HIPS) - (HEIGHT + rise)).abs() < 1e-3);
        let (rise, _) = planted(&skeleton, &unit, 0.0, 40);
        assert!((rise + 5.0).abs() < 1e-2, "{rise}");
    }

    #[test]
    fn both_feet_stand_on_the_ground_as_it_leans() {
        let skeleton = skeleton();
        let (_, joints) = planted(&skeleton, &unit(follow()), 0.0, 40);
        let [high, low] = FEET.map(|foot| height(&joints, foot) - THICKNESS);
        assert!((high - 5.0).abs() < 1e-2, "{high}");
        assert!((low + 5.0).abs() < 0.1, "{low}");
        let up = joints.in_slot(FEET[0]).expect("a foot").matrix3.y_axis;
        assert!(Vec3::from(up).abs_diff_eq(Vec3::new(-0.5, 1.0, 0.0).normalize(), 1e-5));
    }

    #[test]
    fn a_foot_left_alone_stays_where_its_clip_puts_it() {
        let skeleton = skeleton();
        let feet = PlantedFeet {
            reach: 10.0,
            free: vec![1],
            stiff: vec![0],
        };
        let (rise, joints) = planted(&skeleton, &unit(FootPlanting::Follow(feet)), 0.0, 40);
        assert!((rise - 5.0).abs() < 1e-2, "the only foot is under the ground");
        assert!((height(&joints, FEET[1]) - (THICKNESS + rise)).abs() < 1e-3);
        let [foot, knee] = [FEET[0], FEET[0] - 1].map(|slot| joints.in_slot(slot).expect("a joint"));
        assert_eq!(foot.matrix3, knee.matrix3, "it only turns with its leg");
    }

    #[test]
    fn a_clip_can_only_raise_the_feet() {
        let skeleton = skeleton();
        let feet = PlantedFeet {
            reach: 10.0,
            free: Vec::new(),
            stiff: Vec::new(),
        };
        let (rise, joints) = planted(&skeleton, &unit(FootPlanting::Lift(feet)), 0.0, 1);
        let feet = FEET.map(|foot| height(&joints, foot) - THICKNESS);
        assert!(rise.abs() < f32::EPSILON);
        assert!((feet[0] - 5.0).abs() < 1e-3 && feet[1].abs() < 1e-3, "{feet:?}");
    }

    #[test]
    fn the_hips_come_back_once_nothing_holds_the_feet() {
        let skeleton = skeleton();
        let (rise, joints) = planted(&skeleton, &unit(FootPlanting::Release), -5.0, 1);
        assert_eq!((rise, height(&joints, HIPS)), (-4.0, HEIGHT - 4.0));
        let (rise, joints) = planted(&skeleton, &unit(FootPlanting::Drop), -5.0, 1);
        assert_eq!((rise, height(&joints, HIPS)), (-4.0, HEIGHT));
    }
}
