use capsule_model::scene::ScreenPart;
use capsule_simulation::battle::{Battle, BattleUnit};
use capsule_simulation::unit::UnitId;
use glam::Vec3;
use serde::Serialize;

use crate::board::LayerCamera;

/// Depths a flat layer gives to what is in front of the camera.
const SEEN_DEPTHS: std::ops::RangeInclusive<f32> = 0.0..=1.0;
/// Position of the first joint of a skeleton, that all the others hang from.
const ROOT_JOINT: usize = 0;

/// A view of a battle, as a screen over the battle knows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SeatReport {
    /// Position in the list of the unit the view belongs to.
    pub unit: usize,
    /// Position in the list of the unit the view shows, another one once the first one is out.
    pub shown: usize,
    /// Whether a player has the view.
    pub is_player: bool,
    /// Position of the controller of that player, or nothing when any of them will do.
    pub port: Option<usize>,
    /// Position of the view among those that share the screen, some of which can be empty.
    pub position: usize,
    /// Position of the view among those this computer shows, or nothing when another computer shows it.
    pub place: Option<usize>,
    /// Whether the view is on the screen for now.
    pub is_on_screen: bool,
    /// Left, top, width and height of the view, in shares of the screen.
    pub part: [f32; 4],
    /// Direction the player looks at, in degrees.
    pub view: f32,
    /// Whether the camera shows something else than the unit.
    pub is_watching: bool,
    /// Where the view shows the root of the skeleton of each unit of the list, or nothing when it is not in front of the camera.
    pub roots: Vec<Option<[f32; 2]>>,
    /// Where the view shows what each unit of the list aims at, or nothing when it is not in front of the camera.
    pub aims: Vec<Option<[f32; 2]>>,
}

/// What a view is made from.
#[derive(Debug, Clone)]
pub struct SeenSeat {
    /// Unit this seat belongs to.
    pub unit: UnitId,
    /// Unit the camera follows, which may be a teammate after a loss.
    pub shown: UnitId,
    /// Whether a player controls the seat.
    pub is_player: bool,
    /// Controller number, absent for combined controls or a CPU.
    pub port: Option<usize>,
    /// Position among the views in the match.
    pub position: usize,
    /// Heading of the follow camera in degrees.
    pub view: f32,
    /// Eye and focus of the visible camera, absent for a remote view.
    pub look: Option<(Vec3, Vec3)>,
    /// Current viewport or the last one when the camera is hidden.
    pub part: ScreenPart,
    /// Position of the view among those this computer shows, or nothing when another computer shows it.
    pub place: Option<usize>,
    /// Vertical field of view of that camera, in degrees.
    pub field_of_view: f32,
    /// Whether the camera shows something else than the unit.
    pub is_watching: bool,
}

impl SeatReport {
    /// Reads a view of a battle.
    pub(super) fn new(battle: &Battle, seen: &SeenSeat) -> Self {
        let part = seen.part;
        Self {
            unit: seen.unit.index(),
            shown: seen.shown.index(),
            is_player: seen.is_player,
            port: seen.port,
            position: seen.position,
            place: seen.place,
            is_on_screen: seen.look.is_some(),
            part: [part.corner.x, part.corner.y, part.size.x, part.size.y],
            view: seen.view,
            is_watching: seen.is_watching,
            roots: battle.units().map(|(_, unit)| seen.show(root_of(unit))).collect(),
            aims: battle
                .units()
                .map(|(id, _)| seen.show(battle.place_aimed_at(id)?))
                .collect(),
        }
    }
}

impl SeenSeat {
    /// Where the view shows a place, on a flat layer drawn on the same part of the screen.
    fn show(&self, place: Vec3) -> Option<[f32; 2]> {
        let (eye, focus) = self.look?;
        let camera = LayerCamera::Free {
            eye,
            focus,
            field_of_view: self.field_of_view,
            roll: 0.0,
        };
        let shown = camera.project(place, self.part);
        SEEN_DEPTHS
            .contains(&shown.z)
            .then(|| shown.truncate().to_array())
    }
}

/// Place of the root of the skeleton of a unit.
fn root_of(unit: &BattleUnit) -> Vec3 {
    unit.pose().joint(Some(ROOT_JOINT)).translation.into()
}
