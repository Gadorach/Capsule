use std::collections::BTreeMap;

use crate::battle::{Battle, BattleEvent, BattleUnit};
use crate::unit::UnitId;
use capsule_content::definition::borg::BorgCamera;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::{CameraDefinition, CameraShots, ViewLayout};

use super::{AimedPoint, CameraOrder, FollowCamera, FollowedUnit, SeenSubject};

/// How the cameras of the views of a battle follow the units.
#[derive(Debug, Clone, PartialEq)]
pub struct CameraRig {
    /// How they move.
    pub definition: CameraDefinition,
    /// Ways they show for a moment what a unit does.
    pub shots: BTreeMap<DefinitionId, CameraShots>,
    /// How the views share the screen.
    pub layout: ViewLayout,
}

impl CameraRig {
    /// The cameras of a number of players.
    pub fn new(
        definition: CameraDefinition,
        shots: BTreeMap<DefinitionId, CameraShots>,
        players: usize,
    ) -> Self {
        Self {
            layout: definition.layout(players),
            definition,
            shots,
        }
    }

    /// A camera behind a unit.
    pub fn behind(&self, unit: &BattleUnit) -> FollowCamera {
        let camera = Self::camera_of(unit);
        let followed = FollowedUnit {
            position: unit.state().feet(),
            facing: unit.state().facing,
            focus_height: camera.height * self.layout.height,
            distance: camera.maximum_distance * self.layout.distance * self.definition.start_distance,
        };
        FollowCamera::new(self.definition.clone(), self.around(unit), followed)
    }

    /// Follows a seat's current unit. Reports a cut so that a frontend
    /// can also drop any shot it was showing of the previous fighter.
    pub fn track(&self, camera: &mut FollowCamera, battle: &Battle, previous: UnitId, shown: UnitId) -> bool {
        let Some(unit) = battle.unit(shown) else {
            return false;
        };
        let events = battle.events();
        let arrived = events.contains(&BattleEvent::Arrived { unit: shown })
            && !events.contains(&BattleEvent::Relieved { unit: shown });
        let cut = arrived || shown != previous;
        if cut {
            *camera = self.behind(unit);
        }
        let state = unit.state();
        camera.advance(&CameraOrder {
            borg: self.around(unit),
            position: state.feet(),
            height: unit.profile().borg.body.height * state.size,
            target: state.target.map(|target| AimedPoint {
                unit: target.unit.index(),
                point: target.point,
            }),
            is_swift: state.stands_on_unit() || self.definition.swift.is_for(&state.body.role),
            held_after: self.definition.held.ticks_after(
                state.conditions.keys().map(|name| name.as_str()),
                state.body.is_hidden.then_some(state.body.role.as_str()),
            ),
        });
        cut
    }

    /// Where a camera stays around a unit, which is farther when it is large or when its view is small.
    pub fn around(&self, unit: &BattleUnit) -> BorgCamera {
        let size = 1.0 + (unit.state().shown_size() - 1.0) * self.definition.size_share;
        let camera = self.distant(Self::camera_of(unit));
        BorgCamera {
            height: camera.height * size,
            minimum_distance: camera.minimum_distance * size,
            maximum_distance: camera.maximum_distance * size,
            ..camera
        }
    }

    /// A unit shown by a camera that does not follow it, `joint` being the one it turns to.
    pub fn subject(&self, unit: &BattleUnit, joint: Option<usize>) -> SeenSubject {
        let borg = &unit.profile().borg;
        let state = unit.state();
        SeenSubject {
            point: unit.pose().joint(joint).translation.into(),
            position: state.position,
            facing: state.facing,
            size: state.shown_size(),
            camera: self.distant(borg.camera),
            height_share: self.layout.height,
            end: borg.camera.end,
        }
    }

    /// The camera of a borg, farther when its view is small.
    fn distant(&self, camera: BorgCamera) -> BorgCamera {
        BorgCamera {
            minimum_distance: camera.minimum_distance * self.layout.distance,
            maximum_distance: camera.maximum_distance * self.layout.distance,
            ..camera
        }
    }

    /// Where a camera stays around a unit of the usual size in a view that takes the whole screen.
    fn camera_of(unit: &BattleUnit) -> BorgCamera {
        let borg = &unit.profile().borg;
        borg.camera.during(&unit.state().body.role, &borg.role_views)
    }
}
