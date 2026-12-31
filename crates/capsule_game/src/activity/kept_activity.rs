use capsule_screen::saved::SavedSlots;

use super::current_activity::Activity;
use super::loading::ActivityOrder;
use super::waiting_activity::WaitingActivity;

/// What the player was doing before the editors showed something else, which is there again afterwards.
#[derive(Debug)]
pub(super) struct KeptActivity {
    /// What was there.
    pub(super) activity: Activity,
    /// How it was asked for.
    pub(super) order: ActivityOrder,
    /// What was waiting under it.
    pub(super) waiting: Vec<WaitingActivity>,
    /// What the player keeps, which nothing that is shown instead changes.
    pub(super) saved: SavedSlots,
}

impl KeptActivity {
    /// Everything that goes on again afterwards.
    pub(super) fn activities_mut(&mut self) -> impl Iterator<Item = &mut Activity> {
        let waiting = self.waiting.iter_mut().map(|waiting| &mut waiting.activity);
        std::iter::once(&mut self.activity).chain(waiting)
    }
}
