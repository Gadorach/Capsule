use super::current_activity::Activity;
use super::loading::ActivityOrder;

/// What goes on once the screen it has asked for closes.
#[derive(Debug)]
pub(super) struct WaitingActivity {
    /// What waits.
    pub(super) activity: Activity,
    /// How it was asked for.
    pub(super) order: ActivityOrder,
}
