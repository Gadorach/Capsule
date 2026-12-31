use std::collections::VecDeque;

use capsule_screen::player::PrintedLine;
use rhai::Dynamic;

use super::RunFailure;
use crate::activity::GameSession;

/// How many lines are kept.
const KEPT_LINES: usize = 1000;

/// What the scripts have written and remembered while they were tried.
#[derive(Debug, Clone, Default)]
pub struct TrialLog {
    /// What they have written, the last lines only.
    pub lines: VecDeque<PrintedLine>,
    /// Why they have stopped, if they have.
    pub failure: Option<RunFailure>,
    /// What the screen remembered at the end.
    pub memory: Option<Dynamic>,
}

impl TrialLog {
    /// Keeps what the scripts have written since the last call.
    pub fn follow(&mut self, session: &GameSession) {
        self.lines.extend(session.take_printed());
        let forgotten = self.lines.len().saturating_sub(KEPT_LINES);
        self.lines.drain(..forgotten);
    }

    /// Ends what is tried, and keeps what its screen remembers.
    pub fn end(&mut self, session: &mut GameSession) {
        self.follow(session);
        self.memory = session.screen().map(|screen| screen.memory().flatten_clone());
        session.end_trial();
    }
}
