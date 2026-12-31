use glam::Vec2;

use super::{ReserveStep, TargetAsk};
use crate::angle::Heading;

/// What the controls mean for a unit during a tick.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct UnitInput {
    /// Whether a direction is held.
    pub moves: bool,
    /// The direction held, or the last one that was.
    pub heading: Heading,
    /// Where the player looks, which is ahead for the stick.
    pub view: Heading,
    /// Side the stick is held to: 1 to the left, -1 to the right, 0 to none.
    pub side: f32,
    /// Way the stick is held: 1 ahead, -1 back, 0 to none.
    pub ahead: f32,
    /// Whether the jump button is down.
    pub jump: bool,
    /// Whether the jump button has just been pressed.
    pub jump_pressed: bool,
    /// Whether the jump button was pressed a short time ago.
    pub jump_asked: bool,
    /// Whether the attack button is down.
    pub attack: bool,
    /// Whether the attack button has just been pressed.
    pub attack_pressed: bool,
    /// Whether the button of the special attack is down.
    pub special: bool,
    /// Whether the button of the special attack has just been pressed.
    pub special_pressed: bool,
    /// Whether the burst button is held.
    pub burst: bool,
    /// Whether the burst button has just been pressed.
    pub burst_pressed: bool,
    /// The target asked by the button that has just been pressed.
    pub target_ask: Option<TargetAsk>,
    /// Whether the button that aims at an ally is down.
    pub ally_target: bool,
    /// Whether the unit keeps its target for now.
    pub keeps_target: bool,
    /// Whether the button that calls the chosen borg of the reserve is down.
    pub exchange: bool,
    /// The borg of the reserve asked by the button that has just been pressed.
    pub reserve_step: Option<ReserveStep>,
    /// Where the last push of the stick goes while no move has used it, or nowhere.
    ///
    /// It has 1 for the left or -1 for the right, then 1 for ahead or -1 for back.
    pub push: Vec2,
    /// Number of buttons and of ways of the stick that have just been pressed.
    pub presses: u32,
}

impl UnitInput {
    /// Whether the stick was pushed at once a short time ago, and no move has used it.
    pub fn moves_anew(&self) -> bool {
        self.push != Vec2::ZERO
    }

    /// Where the last push of the stick goes on the stage.
    pub fn push_heading(&self) -> Heading {
        self.view.turned(Heading::of(self.push).degrees())
    }
}
