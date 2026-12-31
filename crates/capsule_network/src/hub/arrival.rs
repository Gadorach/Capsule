use std::collections::VecDeque;
use std::time::Duration;

use crate::message::HostMessage;

/// How far somebody is who comes into a game that goes on.
#[derive(Debug, Default)]
pub struct Arrival {
    /// What they are still to be told of what the others have played, or nothing when they have not been told where to take the game up yet.
    pub logs: Option<VecDeque<HostMessage>>,
    /// When they have been told a part of it for the last time.
    pub told_at: Duration,
}

impl Arrival {
    /// Whether they are told all of what the others play from now on.
    pub const fn hears(&self) -> bool {
        self.logs.is_some()
    }

    /// Whether they have been told everything that was played before.
    pub fn knows_all(&self) -> bool {
        self.logs.as_ref().is_some_and(VecDeque::is_empty)
    }
}
