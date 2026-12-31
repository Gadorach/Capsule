use capsule_content::definition::VeilDefinition;
use capsule_simulation::battle::{Battle, BattleUnit};
use capsule_simulation::contact::ConvexVolume;
use capsule_simulation::unit::UnitId;

use super::{SolidPiece, VeiledPiece};
use crate::battle::camera::CameraLook;

/// Opacity of what nothing is seen through.
const OPAQUE: f32 = 1.0;

/// What a camera sees through, because it hides the unit the camera follows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Veil {
    /// Pieces of the stage.
    pieces: Vec<VeiledPiece>,
    /// Whether the camera is under the floor.
    is_under_floor: bool,
    /// Opacity of each obstacle.
    obstacles: Vec<f32>,
    units: Vec<UnitId>,
}

/// What is needed to know what a camera sees through.
#[derive(Debug, Clone, Copy)]
pub struct VeilRequest<'a> {
    /// How much is left of what is seen through.
    pub rules: &'a VeilDefinition,
    /// The battle.
    pub battle: &'a Battle,
    /// What the stage is made of.
    pub solids: &'a [SolidPiece],
    /// Where the camera is.
    pub look: &'a CameraLook,
    /// The unit the camera follows, or nothing when it shows something else, which no unit hides.
    pub follows: Option<UnitId>,
}

impl Veil {
    /// Nothing is seen through.
    pub const fn nothing() -> Self {
        Self {
            pieces: Vec::new(),
            is_under_floor: false,
            obstacles: Vec::new(),
            units: Vec::new(),
        }
    }

    /// What the camera sees through a tick later.
    pub fn next(&self, request: &VeilRequest) -> Self {
        let VeilRequest {
            rules,
            battle,
            solids,
            look,
            follows,
        } = *request;
        let sight = ConvexVolume::segment(look.eye, look.focus);
        let eye = ConvexVolume::point(look.eye);
        let touches = |volumes: &[ConvexVolume], other: &ConvexVolume| {
            volumes.iter().any(|volume| volume.contact(other).is_some())
        };
        let hides = |volumes: &[ConvexVolume]| touches(volumes, &sight);
        let pieces = solids.iter().filter(|solid| hides(&solid.volumes));
        let pieces = pieces.map(|solid| VeiledPiece {
            piece: solid.piece,
            is_around_the_eye: touches(&solid.volumes, &eye),
        });
        let obstacles = battle.obstacles().iter().enumerate();
        let obstacles = obstacles.map(|(index, obstacle)| {
            let opacity = self.obstacles.get(index).copied().unwrap_or(OPAQUE);
            faded(rules, opacity, hides(&obstacle.volumes()))
        });
        let is_other = |&(id, unit): &(UnitId, &BattleUnit)| {
            let state = unit.state();
            Some(id) != follows && !state.is_gone && !state.body.is_hidden
        };
        let units = battle.units().filter(|_| follows.is_some()).filter(is_other);
        Self {
            pieces: pieces.collect(),
            is_under_floor: battle.arena().is_under(look.eye),
            obstacles: obstacles.collect(),
            units: units
                .filter(|(_, unit)| hides(&unit.push_volumes()))
                .map(|(id, _)| id)
                .collect(),
        }
    }

    /// The pieces of the stage it sees through.
    pub fn pieces(&self) -> &[VeiledPiece] {
        &self.pieces
    }

    /// Whether the camera is under the floor of the stage, which it sees through too.
    pub const fn is_under_floor(&self) -> bool {
        self.is_under_floor
    }

    /// Opacity of the shape of an obstacle, unless it is seen as it is.
    pub fn obstacle(&self, index: usize) -> Option<f32> {
        let opacity = self.obstacles.get(index).copied();
        opacity.filter(|&opacity| opacity < OPAQUE)
    }

    /// Whether it sees through a unit.
    pub fn covers(&self, unit: UnitId) -> bool {
        self.units.contains(&unit)
    }
}

/// Opacity of an obstacle a tick later.
fn faded(rules: &VeilDefinition, opacity: f32, hides: bool) -> f32 {
    if hides {
        if opacity > rules.obstacles {
            rules.obstacles
        } else {
            (opacity - rules.step).max(rules.least_obstacles)
        }
    } else if opacity < rules.obstacles {
        opacity + rules.step
    } else {
        OPAQUE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: VeilDefinition = VeilDefinition {
        units: 0.4,
        blink_ticks: 2,
        decor: 0.5,
        obstacles: 0.5,
        least_obstacles: 0.25,
        step: 0.125,
    };

    #[test]
    fn an_obstacle_fades_little_by_little_and_comes_back() {
        let mut opacity = OPAQUE;
        let mut after = |hides| {
            opacity = faded(&RULES, opacity, hides);
            opacity
        };
        assert_eq!([after(true), after(true), after(true)], [0.5, 0.375, 0.25]);
        assert_eq!([after(true), after(false), after(false)], [0.25, 0.375, 0.5]);
        assert_eq!([after(false), after(false)], [OPAQUE, OPAQUE]);
    }
}
