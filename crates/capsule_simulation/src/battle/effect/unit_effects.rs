use std::collections::BTreeMap;

use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::effect::{
    EffectDefinition, EffectReturn, EffectSpot, NamedJoint, SideSpot, SpotJoint,
};
use glam::{Mat3, Vec3};
use rhai::ImmutableString;

use super::{EffectAnchor, EffectOrder, EffectPoint};
use crate::arena::{Arena, StageSide};
use crate::battle::BattleUnit;
use crate::battle::orientation::{pointing_along, pointing_with_height, standing_along};
use crate::unit::UnitId;

/// Share of the height of a unit from which it is too high for what lies on the floor.
const HIGH: f32 = 0.5;

/// What the units go on making, tick after tick.
#[derive(Debug, Default)]
pub(in crate::battle) struct UnitEffects {
    repeated: BTreeMap<(UnitId, ImmutableString), Repeated>,
}

/// The last effect of a kind that a unit has made.
#[derive(Debug, Clone, Copy)]
struct Repeated {
    /// Ticks since then.
    ticks: f32,
    /// Where the unit was.
    place: Vec3,
}

impl Repeated {
    /// What is known of an effect once a tick begins, and whether it appears in it.
    ///
    /// `last` is what was known before, `place` where the unit is and `size` its size.
    fn next(last: Option<Self>, again: EffectReturn, place: Vec3, size: f32) -> (Self, bool) {
        let is_far = |last: &Self| {
            let distance = last.place.distance(place);
            again.distance.is_some_and(|limit| distance >= limit * size)
        };
        match (last, again.first) {
            (Some(last), _) if last.ticks < again.ticks && !is_far(&last) => (last, false),
            (None, Some(first)) if first > 0.0 => {
                let ticks = again.ticks - first;
                (Self { ticks, place }, false)
            }
            _ => (Self { ticks: 0.0, place }, true),
        }
    }
}

/// A unit that makes effects.
#[derive(Clone, Copy)]
pub(in crate::battle) struct UnitScene<'a> {
    pub(in crate::battle) id: UnitId,
    pub(in crate::battle) unit: &'a BattleUnit,
    pub(in crate::battle) arena: &'a Arena,
}

impl UnitScene<'_> {
    /// Where an effect of the unit appears, by its name, unless the unit is too high for it.
    pub(in crate::battle) fn order(
        &self,
        (name, definition): (&DefinitionId, &EffectDefinition),
    ) -> Option<EffectOrder> {
        let spot = &definition.spot;
        let state = self.unit.state();
        let borg = &self.unit.profile().borg;
        let body = &borg.body;
        let again = if spot.counts_size_twice { state.size } else { 1.0 };
        let size = spot.size * self.size(spot) * again;
        let way = state.heading.vector();
        let mut joint = spot.joint.and_then(|joint| match joint {
            SpotJoint::Numbered(joint) => Some(joint),
            SpotJoint::Named(NamedJoint::Head) => body.head_joint,
            SpotJoint::Named(NamedJoint::Trunk) => body.trunk_joint,
        });
        let mut offset = spot.offset;
        if spot.is_on_any_point {
            let chosen = (state.chance * borg.power_points.len() as f32) as usize;
            let point = borg.power_points.get(chosen)?;
            joint = Some(point.joint);
            offset = point.offset;
        }
        if spot.changes_side && state.layer().animation.is_mirrored {
            (joint, offset) = across(&borg.mirrored_joints, joint, offset);
        }
        let holder = match &spot.part {
            Some(part) => Some(self.unit.pose().placed_part(borg, part)?),
            None => joint.map(|joint| self.unit.pose().joint(Some(joint))),
        };
        let (place, axes) = match holder {
            Some(joint) => {
                let height = Vec3::from(joint.matrix3.y_axis).normalize_or(Vec3::Y);
                let axes = if spot.turns_with_joint {
                    let turned = spot
                        .axes_joint
                        .map_or(joint, |axes| self.unit.pose().joint(Some(axes)));
                    let [height, way] = [turned.matrix3.y_axis, turned.matrix3.z_axis].map(Vec3::from);
                    pointing_with_height(way.normalize_or(Vec3::Z), height.normalize_or(Vec3::Y))
                } else if spot.leans {
                    pointing_with_height(way, height)
                } else {
                    pointing_along(way)
                };
                (joint.transform_point3(offset.into()), axes)
            }
            None => {
                let axes = pointing_along(way);
                (state.position + axes * (Vec3::from(offset) * size), axes)
            }
        };
        let place = if spot.is_on_floor {
            self.on_floor(place, spot.floor_reach)?
        } else {
            place
        };
        let axes = spot.stands_along.map_or(axes, |joint| {
            let joint = self.unit.pose().joint(Some(joint));
            standing_along(Vec3::from(joint.matrix3.z_axis).normalize_or(Vec3::Y))
        });
        let (place, axes, size) = match spot.side {
            Some(side) => {
                let (place, axes) = self.on_side(side, place.y);
                (place, axes, spot.size)
            }
            None => (place, axes, size),
        };
        Some(EffectOrder {
            maker: self.id,
            frame: state
                .effect_frames
                .get(name.as_str())
                .copied()
                .unwrap_or(state.team as f32),
            place,
            axes,
            size,
            anchor: spot.follows.then_some(EffectAnchor::Maker),
            points: if definition.pieces.iter().any(|piece| piece.is_on_points) {
                self.points()
            } else {
                Vec::new()
            },
        })
    }

    /// How large the unit is for an effect, whose spot tells if its bulk counts.
    fn size(&self, spot: &EffectSpot) -> f32 {
        let bulk = if spot.counts_bulk {
            self.unit.profile().borg.body.bulk
        } else {
            1.0
        };
        self.unit.state().size * bulk
    }

    /// A place on the side of the stage the unit is the nearest to, and the axes of what is there.
    fn on_side(&self, side: SideSpot, height: f32) -> (Vec3, Mat3) {
        let position = self.unit.state().position;
        let StageSide { inwards, distance } = self.arena.nearest_side(position);
        let axes = pointing_along(inwards);
        let place = match side {
            SideSpot::Before(gap) => position.with_y(height) + inwards * (gap - distance),
            SideSpot::From(place) => axes * Vec3::from(place),
        };
        (place, axes)
    }

    /// The points of the body of the unit where a power shows.
    fn points(&self) -> Vec<EffectPoint> {
        let points = self.unit.profile().borg.power_points.iter();
        let points = points.map(|point| {
            let joint = self.unit.pose().joint(Some(point.joint));
            EffectPoint {
                place: joint.transform_point3(point.offset.into()),
                size: point.size,
            }
        });
        points.collect()
    }

    /// What the unit stands on or the floor under a place, unless it is too far.
    fn on_floor(&self, place: Vec3, reach: Option<f32>) -> Option<Vec3> {
        let height = self.unit.body().height;
        let floor = self.unit.carrier_height().unwrap_or_else(|| {
            let floor = self.arena.floor_at(place.x, place.z, place.y + height);
            floor.height
        });
        let is_near = (place.y - floor).abs() < reach.unwrap_or(height * HIGH);
        is_near.then(|| place.with_y(floor))
    }
}

/// The joint of the other side of a body, and the offset from there.
fn across(sides: &[usize], joint: Option<usize>, [x, y, z]: [f32; 3]) -> (Option<usize>, [f32; 3]) {
    let joint = joint.map(|joint| sides.get(joint).copied().unwrap_or(joint));
    (joint, [-x, y, z])
}

impl UnitEffects {
    /// Keeps among the effects a unit asks for in a tick those that appear, and forgets the ones it does not go on making.
    pub(in crate::battle) fn choose<'a>(
        &mut self,
        scene: &UnitScene,
        asked: impl IntoIterator<Item = (ImmutableString, &'a EffectDefinition)>,
    ) -> Vec<ImmutableString> {
        let state = scene.unit.state();
        let mut appearing = Vec::new();
        let mut repeated = BTreeMap::new();
        for (name, definition) in asked {
            let key = (scene.id, name.clone());
            let Some(again) = definition.again else {
                appearing.push(name);
                continue;
            };
            let size = scene.size(&definition.spot);
            let last = self.repeated.get(&key).copied();
            let (last, appears) = Repeated::next(last, again, state.position, size);
            if appears {
                appearing.push(name);
            }
            let last = Repeated {
                ticks: last.ticks + state.tempo,
                ..last
            };
            repeated.insert(key, last);
        }
        self.repeated.retain(|(unit, _), _| *unit != scene.id);
        self.repeated.append(&mut repeated);
        appearing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_mirrored_body_shows_is_on_its_other_side() {
        let sides = [0, 2, 1];
        assert_eq!(
            across(&sides, Some(1), [5.0, 1.0, 2.0]),
            (Some(2), [-5.0, 1.0, 2.0])
        );
        assert_eq!(across(&sides, Some(9), [0.0; 3]).0, Some(9));
    }

    #[test]
    fn an_effect_appears_at_once_or_after_its_first_wait_then_again_after_each_pause() {
        let ticks_of = |again: EffectReturn| {
            let mut last = None;
            let appearing = (0..9).filter(|_| {
                let (next, appears) = Repeated::next(last, again, Vec3::ZERO, 1.0);
                last = Some(Repeated {
                    ticks: next.ticks + 1.0,
                    ..next
                });
                appears
            });
            appearing.collect::<Vec<_>>()
        };
        let again = EffectReturn {
            ticks: 3.0,
            distance: None,
            first: None,
        };
        assert_eq!(ticks_of(again), [0, 3, 6]);
        let late = EffectReturn {
            first: Some(3.0),
            ..again
        };
        assert_eq!(ticks_of(late), [3, 6]);
        let sooner = EffectReturn {
            first: Some(2.0),
            ..again
        };
        assert_eq!(ticks_of(sooner), [2, 5, 8]);
    }

    #[test]
    fn an_effect_appears_sooner_once_its_unit_has_gone_far_enough() {
        let again = EffectReturn {
            ticks: 8.0,
            distance: Some(100.0),
            first: None,
        };
        let last = Repeated {
            ticks: 1.0,
            place: Vec3::ZERO,
        };
        let appears = |away: f32, size| Repeated::next(Some(last), again, Vec3::X * away, size).1;
        assert!(!appears(99.0, 1.0));
        assert!(appears(100.0, 1.0));
        assert!(!appears(100.0, 2.0));
    }
}
