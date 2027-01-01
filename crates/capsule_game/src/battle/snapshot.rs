use capsule_content::definition::common::DefinitionId;
use capsule_model::motion::Stride;
use capsule_model::skeleton::{HeldPart, Pose};
use capsule_simulation::battle::BattleUnit;
use capsule_simulation::battle::jet::{FlamePoser, PosedFlame};
use capsule_simulation::unit::{PartSurface, VeiledPart};
use glam::Vec3;

use super::camera::CameraLook;
use super::loaded_model::LoadedModel;
use super::posed_figure::visible_parts;
use super::shadow::PosedShadow;

/// Longest move of a unit in one tick that is never taken for a jump to another place.
const FREE_STEP: f32 = 60.0;

/// A unit in a pose, placed in the world.
#[derive(Debug, Clone, PartialEq)]
pub struct PosedUnit {
    /// The borg it is.
    pub borg: DefinitionId,
    /// Its joints.
    pub pose: Pose,
    /// Whether each part of its model is drawn.
    pub visible_parts: Vec<bool>,
    /// The parts that play the movement its model keeps for them.
    pub surfaces: Vec<PartSurface>,
    /// The parts that always face the camera.
    pub facing_parts: Vec<HeldPart>,
    /// The parts that are seen through.
    pub veiled_parts: Vec<VeiledPart>,
    /// How little it lets itself be seen through, or nothing when it does not.
    pub opacity: Option<f32>,
    /// Whether it is on the stage.
    pub is_present: bool,
    /// Its shadows.
    pub shadows: Vec<PosedShadow>,
    /// The flames of its jets.
    pub flames: Vec<PosedFlame>,
    /// Its double, if it has one.
    pub double: Option<PosedDouble>,
    /// Point between its feet.
    position: Vec3,
    /// Its movement in the last tick.
    stride: Stride,
}

/// The double of a unit in its pose, placed in the world.
#[derive(Debug, Clone, PartialEq)]
pub struct PosedDouble {
    /// Its joints.
    pub pose: Pose,
    /// Whether each part of its model is drawn.
    pub visible_parts: Vec<bool>,
    /// How little it is seen through, or nothing when it is not.
    pub opacity: Option<f32>,
}

/// What is needed to see a unit as it is after a tick.
#[derive(Debug, Clone)]
pub struct PosedUnitRequest<'a> {
    /// The unit.
    pub unit: &'a BattleUnit,
    /// Its model.
    pub model: Option<&'a LoadedModel>,
    /// Its shadows.
    pub shadows: Vec<PosedShadow>,
    /// The unit a tick before.
    pub before: Option<&'a PosedUnit>,
    /// Ticks since the start of the battle.
    pub tick: usize,
}

/// What a battle looks like after a tick.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    /// The units.
    pub units: Vec<PosedUnit>,
    /// The camera of each view.
    pub looks: Vec<CameraLook>,
    /// Ticks since the start of the battle.
    pub tick: usize,
}

impl PosedUnit {
    /// A unit as it is now.
    pub fn new(request: PosedUnitRequest) -> Self {
        let PosedUnitRequest {
            unit, model, before, ..
        } = request;
        let posed = unit.pose();
        let part_count = model.map_or(0, |model| model.model().part_count);
        let double = posed.double.as_ref().map(|double| PosedDouble {
            pose: double.pose.clone(),
            visible_parts: visible_parts(part_count, &double.held_parts),
            opacity: (double.opacity < 1.0).then_some(double.opacity),
        });
        let surfaces = model.map(|model| {
            let before = before.map(|before| before.surfaces.as_slice());
            PartSurface::all_after(before.unwrap_or_default(), posed, &model.movements)
        });
        let surfaces = surfaces.unwrap_or_default();
        let position = unit.state().position;
        let flames = FlamePoser {
            unit,
            before: before.map(|before| before.flames.as_slice()).unwrap_or_default(),
            movement: before.map_or(Vec3::ZERO, |before| position - before.position),
            tick: request.tick,
        };
        Self {
            borg: unit.profile().id.clone(),
            pose: posed.pose.clone(),
            visible_parts: visible_parts(part_count, &posed.held_parts),
            surfaces,
            facing_parts: posed.facing_parts.clone(),
            veiled_parts: posed.veiled_parts.clone(),
            opacity: unit.state().opacity,
            is_present: !unit.state().is_gone && !unit.state().body.is_hidden && !unit.state().is_carried,
            shadows: request.shadows,
            flames: flames.flames(),
            double,
            position,
            stride: Stride::default(),
        }
    }

    /// The unit between this moment and the next one, `share` going from 0 to 1.
    pub fn towards(&self, next: &Self, share: f32) -> Self {
        // A unit that has just come back does not come from the place it left, and the joints of two borgs differ.
        if !self.is_present || next.stride.is_jump() || self.borg != next.borg {
            return next.clone();
        }
        let flames = next.flames.iter().map(|flame| {
            let before = self.flames.iter().find(|before| before.place == flame.place);
            before.map_or_else(|| flame.clone(), |before| before.towards(flame, share))
        });
        let shadows = next.shadows.iter().map(|shadow| {
            let before = self.shadows.iter().find(|before| before.joint == shadow.joint);
            before.map_or_else(|| shadow.clone(), |before| before.towards(shadow, share))
        });
        Self {
            surfaces: next.surfaces.iter().map(|surface| surface.at(share)).collect(),
            flames: flames.collect(),
            pose: self.pose.towards(&next.pose, share),
            double: next.double.as_ref().map(|double| PosedDouble {
                pose: self.double.as_ref().map_or_else(
                    || double.pose.clone(),
                    |before| before.pose.towards(&double.pose, share),
                ),
                ..double.clone()
            }),
            shadows: shadows.collect(),
            opacity: next.opacity.map(|opacity| {
                let before = self.opacity.unwrap_or(opacity);
                before + (opacity - before) * share
            }),
            position: self.position.lerp(next.position, share),
            ..next.clone()
        }
    }
}

impl Snapshot {
    /// What a battle looks like after a tick that started from another moment, `looks` being the camera of each view.
    pub fn after(before: Option<&Self>, mut units: Vec<PosedUnit>, mut looks: Vec<CameraLook>) -> Self {
        if let Some(before) = before {
            before.lead(&mut looks);
            for (unit, before) in units.iter_mut().zip(&before.units) {
                let step = (unit.position - before.position).with_y(0.0);
                unit.stride = before.stride.next(step, FREE_STEP);
            }
        }
        Self {
            units,
            looks,
            tick: Self::tick_after(before),
        }
    }

    /// Ticks since the start of the battle, `before` being the moment a tick before.
    pub fn tick_after(before: Option<&Self>) -> usize {
        before.map_or(0, |before| before.tick + 1)
    }

    /// Moves only the cameras, `previous` becoming what they come from.
    pub fn turn_to(&mut self, mut looks: Vec<CameraLook>, previous: &mut Self) {
        self.lead(&mut looks);
        previous.looks = std::mem::replace(&mut self.looks, looks);
    }

    /// Tells the cameras of the next moment where they come from.
    fn lead(&self, looks: &mut [CameraLook]) {
        for (look, before) in looks.iter_mut().zip(&self.looks) {
            *look = look.clone().from(before);
        }
    }

    /// The units on the stage between this moment and the next one, with their positions in the battle.
    pub fn units_towards<'a>(
        &'a self,
        next: &'a Self,
        share: f32,
    ) -> impl Iterator<Item = (usize, PosedUnit)> + 'a {
        let units = next.units.iter().enumerate();
        units
            .filter(|(_, next)| next.is_present)
            .map(move |(index, next)| {
                let before = self.units.get(index);
                (
                    index,
                    before.map_or_else(|| next.clone(), |unit| unit.towards(next, share)),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use capsule_model::skeleton::{Joint, PoseRequest, Skeleton};
    use glam::Affine3A;

    use super::*;

    fn unit(place: Vec3, is_present: bool) -> PosedUnit {
        let joint = Joint {
            parent: None,
            part: 0,
            translation: place,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            inverse_bind: Affine3A::IDENTITY,
        };
        PosedUnit {
            borg: "robot".parse().expect("a valid name"),
            pose: Pose::new(&PoseRequest {
                skeleton: &Skeleton {
                    joints: vec![joint],
                    slots: vec![0],
                },
                layers: &[],
                attachments: &[],
                turns: &[],
                sizes: &[],
                shifts: &[],
                moves_root: true,
            }),
            visible_parts: vec![true],
            surfaces: Vec::new(),
            facing_parts: Vec::new(),
            veiled_parts: Vec::new(),
            opacity: None,
            is_present,
            shadows: Vec::new(),
            flames: Vec::new(),
            double: None,
            position: place,
            stride: Stride::default(),
        }
    }

    fn snapshot(place: Vec3, is_present: bool) -> Snapshot {
        Snapshot::after(None, vec![unit(place, is_present)], Vec::new())
    }

    fn places(from: &Snapshot, to: &Snapshot) -> Vec<Vec3> {
        let units = from.units_towards(to, 0.5);
        units.map(|(_, unit)| unit.position).collect()
    }

    #[test]
    fn half_way_is_in_the_middle() {
        let (from, to) = (snapshot(Vec3::ZERO, true), snapshot(Vec3::X * 4.0, true));
        assert_eq!(places(&from, &to), [Vec3::X * 2.0]);
    }

    #[test]
    fn a_unit_that_jumps_is_there_at_once() {
        let from = snapshot(Vec3::X, true);
        let place = Vec3::X * 1000.0;
        let to = Snapshot::after(Some(&from), vec![unit(place, true)], Vec::new());
        assert_eq!(places(&from, &to), [place]);
    }

    #[test]
    fn a_unit_that_turns_into_another_borg_does_it_at_once() {
        let from = snapshot(Vec3::ZERO, true);
        let mut to = snapshot(Vec3::X * 4.0, true);
        to.units[0].borg = "tank".parse().expect("a valid name");
        assert_eq!(places(&from, &to), [Vec3::X * 4.0]);
    }

    #[test]
    fn a_unit_that_comes_back_appears_at_once() {
        let (gone, back) = (snapshot(Vec3::ZERO, false), snapshot(Vec3::X * 4.0, true));
        assert_eq!(places(&gone, &back), [Vec3::X * 4.0]);
        assert_eq!(places(&back, &gone), []);
    }
}
