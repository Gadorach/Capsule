use crate::arena::Arena;
use crate::battle::{Battle, BattleUnit};
use capsule_content::definition::RovingDefinition;
use glam::Vec3;

use super::RovingSubject;

/// What a camera that goes around by itself knows of a battle.
#[derive(Debug, Clone)]
pub struct RovingScene<'a> {
    /// Where the battle is.
    pub arena: &'a Arena,
    /// The units, in the order of the battle.
    pub subjects: Vec<RovingSubject>,
}

impl<'a> RovingScene<'a> {
    /// Build the list in battle order, retaining slots of inactive units
    /// so the current camera subject remains stable between waves.
    pub fn of(battle: &'a Battle, size_share: f32) -> Self {
        let subjects = battle
            .units()
            .map(|(_, unit)| {
                let state = unit.state();
                let body = &unit.profile().borg.body;
                RovingSubject {
                    position: state.position,
                    centre: unit.target_point(),
                    facing: state.facing,
                    height: body.height * body.scale,
                    camera: unit.profile().borg.camera,
                    size: 1.0 + (state.shown_size() - 1.0) * size_share,
                    target: state.target.as_ref().and_then(|target| {
                        let id = target.as_unit()?;
                        battle.unit(id).map(|_| (id.index(), target.point))
                    }),
                    is_there: BattleUnit::is_fighting(unit),
                    is_free: state.arrival.is_none() && !state.is_carried,
                    is_hurt: matches!(state.body.stance.as_str(), "hurt" | "down"),
                }
            })
            .collect();
        Self {
            arena: battle.arena(),
            subjects,
        }
    }
    /// Height of the floor under an eye that sees a unit.
    pub(super) fn floor_under(&self, eye: Vec3, subject: &RovingSubject) -> f32 {
        self.arena.floor_at(eye.x, eye.z, eye.y + subject.height).height
    }

    /// Lifts an eye that is too near the floor, and tells whether it can see a place from there.
    pub(super) fn sees(
        &self,
        eye: &mut Vec3,
        focus: Vec3,
        subject: &RovingSubject,
        rules: &RovingDefinition,
    ) -> bool {
        let lowest = self.floor_under(*eye, subject) + rules.floor_margin;
        eye.y = eye.y.max(lowest);
        let is_there =
            self.arena.is_near(*eye, rules.side_margin) && eye.y <= self.arena.top() + rules.top_margin;
        // Nothing is known of what is beyond the sides of the stage.
        let is_hidden = self.arena.is_inside(focus)
            && self.arena.is_inside(*eye)
            && self.arena.crossing(focus, *eye).is_some();
        is_there && !is_hidden
    }
}
