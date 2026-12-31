use glam::{Affine3A, Mat3A, Vec3, Vec3A};

use super::{ChainLink, ChainMoment, HangingChain};
use crate::skeleton::Pose;

/// Share of its last movement that a joint goes on with.
const KEPT_MOVEMENT: f32 = 0.1;
/// Largest movement that counts for it.
const LARGEST_MOVEMENT: f32 = 200.0;
/// Size under which a model is too small for its chains to swing.
const SMALLEST_SIZE: f32 = 0.001;
/// How far the ground under a joint can be above or below the one under the previous joint.
const GROUND_STEP: f32 = 10.0;
/// How far a joint that the ground lifts sinks into its clearance.
const SINKING: f32 = 1.0;

/// Where the joints of a chain are.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChainState {
    links: Vec<LinkState>,
}

/// Where a joint of a chain is.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LinkState {
    end: Vec3A,
    /// What it has moved by in the last tick.
    movement: Vec3A,
    /// Direction from its start to its end when nothing moves it.
    way: Vec3A,
    rotation: Mat3A,
}

impl ChainState {
    /// Lets a tick pass, and gives the joints of the chain their places in the pose.
    ///
    /// The first tick leaves them where the pose puts them.
    pub fn follow(&mut self, chain: &HangingChain, pose: &mut Pose, moment: &ChainMoment) {
        if self.links.len() != chain.links.len() {
            self.links = chain
                .links
                .iter()
                .map(|link| LinkState::at_rest(link, pose))
                .collect();
        } else if moment.is_held {
            self.hold(chain, pose, moment.size);
        } else if moment.size >= SMALLEST_SIZE {
            self.swing(chain, pose, moment);
        }
    }

    /// Moves the whole chain with its model.
    pub fn shift(&mut self, movement: Vec3) {
        for link in &mut self.links {
            link.end += Vec3A::from(movement);
        }
    }

    /// Leaves the joints where the next pose puts them.
    pub fn reset(&mut self) {
        self.links.clear();
    }

    fn swing(&mut self, chain: &HangingChain, pose: &mut Pose, moment: &ChainMoment) {
        let size = moment.size;
        let followed = Vec3A::from(moment.movement) * chain.share_of(moment.rises());
        let root = pose.in_slot(0).unwrap_or_default().matrix3;
        let Some(mut start) = first_start(chain, pose) else {
            return;
        };
        let mut ground_before = None;
        for (link, state) in chain.links.iter().zip(&mut self.links) {
            let Some(holder) = pose.in_slot(link.holder) else {
                return;
            };
            let mut before = state.end;
            let kept = state.movement.clamp_length_max(LARGEST_MOVEMENT) * KEPT_MOVEMENT;
            let pushed = before + root * Vec3A::from(link.push) + followed + kept;
            let mut end = start + (pushed - start).normalize_or(Vec3A::Z) * link.length * size;
            let floor = chain.clearance.map(|clearance| {
                let ground = (moment.ground)(end.into());
                let ground = ground_before.map_or(ground, |before: f32| {
                    ground.clamp(before - GROUND_STEP, before + GROUND_STEP)
                });
                ground_before = Some(ground);
                ground + clearance * size
            });
            match floor.filter(|floor| end.y < *floor) {
                Some(floor) => {
                    end.y = floor - SINKING;
                    before = end;
                }
                None => end = within_reach(end, link, holder, size),
            }
            for guard in &chain.guards {
                end = guard.keep_out(end, pose, size);
            }
            let side = holder.matrix3 * Vec3A::from(link.side);
            state.rotation = rotation_along(link, end - start, side);
            state.movement = end - before;
            state.end = end;
            pose.place(link.slot, placement(state.rotation, start, size));
            start = end;
        }
        self.note_ways(chain, pose);
    }

    /// Keeps the shape of the chain while its first joint follows the body.
    fn hold(&self, chain: &HangingChain, pose: &mut Pose, size: f32) {
        let Some(mut start) = first_start(chain, pose) else {
            return;
        };
        for (link, state) in chain.links.iter().zip(&self.links) {
            pose.place(link.slot, placement(state.rotation, start, size));
            start += state.way * link.length * size;
        }
    }

    /// Notes the directions that the chain keeps while nothing moves it.
    fn note_ways(&mut self, chain: &HangingChain, pose: &Pose) {
        let holder = chain.links.first().and_then(|link| pose.in_slot(link.holder));
        let mut start = holder.unwrap_or_default().translation;
        for state in &mut self.links {
            state.way = (state.end - start).normalize_or(Vec3A::Z);
            start = state.end;
        }
    }
}

impl LinkState {
    fn at_rest(link: &ChainLink, pose: &Pose) -> Self {
        let joint = pose.in_slot(link.slot).unwrap_or_default();
        let rotation = Mat3A::from_cols(
            joint.matrix3.x_axis.normalize_or(Vec3A::X),
            joint.matrix3.y_axis.normalize_or(Vec3A::Y),
            joint.matrix3.z_axis.normalize_or(Vec3A::Z),
        );
        Self {
            end: joint.translation,
            movement: Vec3A::ZERO,
            way: rotation * Vec3A::from(link.along),
            rotation,
        }
    }
}

/// Where the first joint of a chain starts, which is where the body holds it.
fn first_start(chain: &HangingChain, pose: &Pose) -> Option<Vec3A> {
    Some(pose.in_slot(chain.links.first()?.slot)?.translation)
}

fn within_reach(end: Vec3A, link: &ChainLink, holder: Affine3A, size: f32) -> Vec3A {
    let centre = holder.transform_point3a(link.centre.into());
    centre + (end - centre).clamp_length_max(link.reach * size)
}

/// The rotation of a joint that goes along a way, its first axis staying the closest to `side`.
fn rotation_along(link: &ChainLink, way: Vec3A, side: Vec3A) -> Mat3A {
    let way = way.normalize_or(Vec3A::Z);
    let across = side.cross(way).normalize_or(Vec3A::Y);
    let side = way.cross(across);
    let along = Vec3A::from(link.along);
    let own = Mat3A::from_cols(Vec3A::X, along, Vec3A::X.cross(along));
    Mat3A::from_cols(side, way, across) * own.transpose()
}

fn placement(rotation: Mat3A, start: Vec3A, size: f32) -> Affine3A {
    Affine3A {
        matrix3: rotation * size,
        translation: start,
    }
}

#[cfg(test)]
mod tests {
    use super::super::ChainGuard;
    use super::*;
    use crate::skeleton::{Joint, PoseRequest, Skeleton};

    const LENGTH: f32 = 10.0;

    /// A body with three joints that hang behind it.
    fn skeleton() -> Skeleton {
        let joint = |parent: Option<usize>, translation| Joint {
            parent,
            part: 0,
            translation,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            inverse_bind: Affine3A::IDENTITY,
        };
        let behind = Vec3::NEG_Z * LENGTH;
        Skeleton {
            joints: vec![
                joint(None, Vec3::Y * 100.0),
                joint(Some(0), behind),
                joint(Some(1), behind),
                joint(Some(2), behind),
            ],
            slots: vec![0, 1, 2, 3],
        }
    }

    fn chain() -> HangingChain {
        let link = |slot| ChainLink {
            slot,
            holder: slot - 1,
            length: LENGTH,
            centre: Vec3::NEG_Z * 2.0 * LENGTH,
            reach: 30.0,
            push: Vec3::NEG_Y,
            side: Vec3::X,
            along: Vec3::NEG_Z,
        };
        HangingChain {
            links: vec![link(1), link(2), link(3)],
            follow_share: 0.3,
            ..HangingChain::default()
        }
    }

    fn pose(position: Vec3) -> Pose {
        let pose = Pose::new(&PoseRequest {
            skeleton: &skeleton(),
            layers: &[],
            attachments: &[],
            turns: &[],
            sizes: &[],
            shifts: &[],
            moves_root: false,
        });
        pose.placed(Affine3A::from_translation(position))
    }

    /// The pose after some ticks of a model that goes ahead by `step` in each of them.
    fn after(chain: &HangingChain, ticks: u16, step: f32) -> Pose {
        let mut state = ChainState::default();
        let mut shown = Pose::default();
        for tick in 0..ticks {
            let movement = Vec3::Z * step;
            shown = pose(movement * f32::from(tick));
            let moment = ChainMoment {
                size: 1.0,
                movement,
                is_airborne: false,
                is_held: false,
                ground: &|_| 0.0,
            };
            state.follow(chain, &mut shown, &moment);
        }
        shown
    }

    fn start_of(pose: &Pose, slot: usize) -> Vec3A {
        pose.in_slot(slot).unwrap_or_default().translation
    }

    #[test]
    fn a_chain_stays_where_the_pose_puts_it_in_its_first_tick() {
        assert_eq!(after(&chain(), 1, 0.0), pose(Vec3::ZERO));
    }

    #[test]
    fn a_chain_falls_and_keeps_its_length() {
        let shown = after(&chain(), 120, 0.0);
        assert!(start_of(&shown, 3).y < 99.0);
        for slot in 1..3 {
            let way = start_of(&shown, slot + 1) - start_of(&shown, slot);
            assert!((way.length() - LENGTH).abs() < 1e-3);
            // The axis of the joint that points to the next one does.
            let along = shown.in_slot(slot).unwrap_or_default().matrix3 * Vec3A::NEG_Z;
            assert!(along.abs_diff_eq(way.normalize(), 1e-3));
        }
    }

    #[test]
    fn a_chain_trails_behind_a_model_that_goes_ahead() {
        let trail = |step| {
            let shown = after(&chain(), 60, step);
            start_of(&shown, 1).z - start_of(&shown, 3).z
        };
        assert!(trail(8.0) > trail(0.0));
    }

    #[test]
    fn the_ground_lifts_a_chain() {
        let clearance = 98.0;
        let chain = HangingChain {
            clearance: Some(clearance),
            ..chain()
        };
        let shown = after(&chain, 120, 0.0);
        assert!(start_of(&shown, 3).y >= clearance - SINKING);
    }

    #[test]
    fn a_chain_stays_out_of_the_body() {
        let guard = ChainGuard::Ball {
            slot: 0,
            centre: Vec3::new(0.0, -10.0, -25.0),
            radius: 9.0,
        };
        let chain = HangingChain {
            guards: vec![guard],
            ..chain()
        };
        let shown = after(&chain, 120, 0.0);
        let middle = Vec3A::new(0.0, 90.0, -25.0);
        assert!(start_of(&shown, 3).distance(middle) > 9.0 - 1e-3);
        let wall = ChainGuard::Wall {
            slot: 0,
            facing: Vec3::NEG_Z,
        };
        let inside = wall.keep_out(Vec3A::new(3.0, 5.0, 4.0), &pose(Vec3::ZERO), 1.0);
        assert!(inside.abs_diff_eq(Vec3A::new(3.0, 5.0, 0.0), 1e-4));
    }

    #[test]
    fn a_held_chain_keeps_its_shape() {
        let chain = chain();
        let mut state = ChainState::default();
        let moment = |is_held| ChainMoment {
            size: 1.0,
            movement: Vec3::ZERO,
            is_airborne: false,
            is_held,
            ground: &|_| 0.0,
        };
        let mut before = Pose::default();
        for _ in 0..30 {
            before = pose(Vec3::ZERO);
            state.follow(&chain, &mut before, &moment(false));
        }
        let mut held = pose(Vec3::ZERO);
        state.follow(&chain, &mut held, &moment(true));
        let way = |pose: &Pose| start_of(pose, 3) - start_of(pose, 2);
        assert!(way(&held).abs_diff_eq(way(&before), 1e-3));
    }
}
