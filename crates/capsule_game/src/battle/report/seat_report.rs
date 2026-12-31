use capsule_model::scene::ScreenPart;
use capsule_screen::board::LayerCamera;
use capsule_simulation::battle::{Battle, BattleUnit};
use glam::Vec3;
use serde::Serialize;

use crate::battle::camera::CameraLook;
use crate::battle::seat::{BattleSeat, SeatControl};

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
pub struct SeenSeat<'a> {
    /// The view.
    pub seat: &'a BattleSeat,
    /// Where its camera is, or nothing when the view is not on the screen.
    pub look: Option<&'a CameraLook>,
    /// Part of the screen it takes, or nothing when the view is not on the screen.
    pub part: Option<ScreenPart>,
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
        let seat = seen.seat;
        let part = seen.frame();
        Self {
            unit: seat.unit.index(),
            shown: seat.shown.index(),
            is_player: seat.control != SeatControl::Nobody,
            port: seat.control.port(),
            position: seat.view,
            place: seen.place,
            is_on_screen: seen.look.is_some(),
            part: [part.corner.x, part.corner.y, part.size.x, part.size.y],
            view: seat.camera.heading().degrees(),
            is_watching: seen.is_watching,
            roots: battle.units().map(|(_, unit)| seen.show(root_of(unit))).collect(),
            aims: battle
                .units()
                .map(|(id, _)| seen.show(battle.place_aimed_at(id)?))
                .collect(),
        }
    }
}

impl SeenSeat<'_> {
    /// Part of the screen the view takes, or took last, the whole one standing for a view that is not shown.
    fn frame(&self) -> ScreenPart {
        self.part.or(self.seat.part).unwrap_or(ScreenPart::WHOLE)
    }

    /// Where the view shows a place, on a flat layer drawn on the same part of the screen.
    fn show(&self, place: Vec3) -> Option<[f32; 2]> {
        let look = self.look?;
        let camera = LayerCamera::Free {
            eye: look.eye,
            focus: look.focus,
            field_of_view: self.field_of_view,
            roll: 0.0,
        };
        let shown = camera.project(place, self.frame());
        SEEN_DEPTHS
            .contains(&shown.z)
            .then(|| shown.truncate().to_array())
    }
}

/// Place of the root of the skeleton of a unit.
fn root_of(unit: &BattleUnit) -> Vec3 {
    unit.pose().joint(Some(ROOT_JOINT)).translation.into()
}
