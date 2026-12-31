use std::collections::BTreeSet;

use rhai::ImmutableString;

use super::BattleUnit;
use crate::unit::{CameraRequest, GlowRequest, MusicCall, UnitSound};

/// What a unit has asked for since the last time it was looked at.
impl BattleUnit {
    /// Takes what the unit has been heard doing since the last call.
    pub(in crate::battle) fn take_sounds(&mut self) -> Vec<UnitSound> {
        std::mem::take(&mut self.scope.unit_mut().sounds)
    }

    /// Makes it show some effects in this tick, by their names.
    pub(in crate::battle) fn ask_effects(&mut self, effects: impl Iterator<Item = ImmutableString>) {
        self.scope.unit_mut().effects.extend(effects);
    }

    /// Whether what it shows for as long as it asks goes on in this tick, though it has not asked again.
    pub(in crate::battle) fn keeps_showing(&self) -> bool {
        self.is_still || self.is_held && !self.state().is_gone
    }

    /// Takes the names of what it has asked to show since the last call, and whether it has stepped heavily.
    pub(in crate::battle) fn take_effects(&mut self) -> (Vec<ImmutableString>, bool) {
        let state = self.scope.unit_mut();
        (
            std::mem::take(&mut state.effects),
            std::mem::take(&mut state.has_trodden),
        )
    }

    /// Takes the pattern the controller of the player starts to vibrate with, if any since the last call.
    pub(in crate::battle) fn take_rumble(&mut self) -> Option<u32> {
        self.scope.unit_mut().rumble.take()
    }

    /// Takes the ticks the unit has asked everyone else to stand still for since the last call.
    pub(in crate::battle) fn take_time_stop(&mut self) -> Option<u32> {
        self.scope.unit_mut().stops_time.take()
    }

    /// Learns whether everyone but one unit stands still.
    pub(in crate::battle) fn learn_time_stop(&mut self, is_stopped: bool) {
        self.scope.unit_mut().time_is_stopped = is_stopped;
    }

    /// Learns whether the others stood still for it in the last tick.
    pub(in crate::battle) fn learn_wait(&mut self, was_waited_for: bool) {
        self.scope.unit_mut().was_waited_for = was_waited_for;
    }

    /// Takes the colours the unit has asked to be added to its own since the last call.
    pub(in crate::battle) fn take_glows(&mut self) -> Vec<GlowRequest> {
        std::mem::take(&mut self.scope.unit_mut().glows)
    }

    /// Takes what the unit has asked of the camera of its player since the last call.
    pub(in crate::battle) fn take_camera_request(&mut self) -> Option<CameraRequest> {
        self.scope.unit_mut().camera.take()
    }

    /// Takes the music it has asked for since the last call.
    pub(in crate::battle) fn take_music(&mut self) -> Option<MusicCall> {
        self.scope.unit_mut().music.take()
    }

    /// Takes the names of the ammunition whose lack has been told since the last call.
    pub(in crate::battle) fn take_missed_ammunition(&mut self) -> BTreeSet<ImmutableString> {
        std::mem::take(&mut self.scope.unit_mut().missed_ammunition)
    }

    /// Tells whether the unit has just exploded.
    pub(in crate::battle) fn take_explosion(&mut self) -> bool {
        std::mem::take(&mut self.scope.unit_mut().explodes)
    }

    /// Whether it calls something, which nothing else hears then.
    pub(in crate::battle) fn answer(&mut self, name: &str) -> bool {
        let calls = &mut self.scope.unit_mut().calls;
        let heard = calls.iter().position(|call| call == name);
        heard.map(|position| calls.swap_remove(position)).is_some()
    }

    /// Forgets what it has called and nothing has heard, and that it has let go of its rays.
    pub(in crate::battle) fn forget_calls(&mut self) {
        let state = self.scope.unit_mut();
        state.calls.clear();
        state.lets_go = false;
    }
}
