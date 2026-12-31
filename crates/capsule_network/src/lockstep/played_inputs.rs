use std::collections::VecDeque;

use super::PlacePlay;
use crate::exchange::InputFrame;
use crate::room::PlacePast;

/// What the computer of a place plays, tick after tick.
#[derive(Debug, Clone)]
pub struct PlayedInputs {
    /// Whether it has come into the game while the others played.
    is_late: bool,
    /// Ticks played before it comes.
    absent: u32,
    /// Ticks played before its first inputs, once it is there.
    quiet: u32,
    /// Its inputs that have not been played yet.
    frames: VecDeque<InputFrame>,
    /// The number of inputs it has given.
    given: u32,
    /// The number of inputs after which it has left, if it has.
    leaves_after: Option<u32>,
}

impl PlayedInputs {
    /// A computer that has not given anything yet.
    pub const fn new(delay: u32) -> Self {
        Self {
            is_late: false,
            absent: 0,
            quiet: delay,
            frames: VecDeque::new(),
            given: 0,
            leaves_after: None,
        }
    }

    /// A computer that comes into the game after some more ticks.
    pub fn coming(absent: u32) -> Self {
        Self {
            is_late: true,
            absent,
            ..Self::new(0)
        }
    }

    /// A computer as the others have known it by a moment, for somebody who takes the game up from there.
    pub fn since(past: PlacePast) -> Self {
        Self {
            given: past.given,
            ..Self::new(past.quiet)
        }
    }

    /// What it has done by now, or nothing when it does not play any more or is still to come.
    pub fn past(&self) -> Option<PlacePast> {
        let given = self.given - self.waiting();
        let is_to_come = self.is_late && given == 0;
        (!is_to_come && !self.is_gone()).then_some(PlacePast {
            quiet: self.quiet,
            given,
        })
    }

    /// The number of its inputs that have not been played yet.
    fn waiting(&self) -> u32 {
        u32::try_from(self.frames.len()).unwrap_or(u32::MAX)
    }

    /// Adds what it plays next.
    pub fn give(&mut self, frame: InputFrame) {
        self.given += 1;
        self.frames.push_back(frame);
    }

    /// Ends what it plays after a number of inputs, or after those that are there.
    pub fn leave(&mut self, ticks: Option<u32>) {
        self.leaves_after.get_or_insert(ticks.unwrap_or(self.given));
    }

    /// Whether it does not play any more.
    pub fn is_gone(&self) -> bool {
        self.absent == 0 && self.quiet == 0 && self.frames.is_empty() && self.has_left()
    }

    /// Whether everything it has given before it left is there.
    fn has_left(&self) -> bool {
        self.leaves_after.is_some_and(|ticks| self.given >= ticks)
    }

    /// Whether what it does at the next tick is known.
    pub fn is_ready(&self) -> bool {
        self.absent > 0 || self.quiet > 0 || !self.frames.is_empty() || self.has_left()
    }

    /// The number of ticks for which what it does is known, those after it has left counting too.
    pub fn known(&self) -> u32 {
        if self.has_left() {
            return u32::MAX;
        }
        let quiet = self.absent.saturating_add(self.quiet);
        quiet.saturating_add(self.waiting())
    }

    /// Goes to the next tick, once what it does is known.
    pub fn advance(&mut self) -> PlacePlay {
        if let Some(absent) = self.absent.checked_sub(1) {
            self.absent = absent;
            return PlacePlay::Gone;
        }
        if let Some(quiet) = self.quiet.checked_sub(1) {
            self.quiet = quiet;
            return PlacePlay::Quiet;
        }
        self.frames.pop_front().map_or(PlacePlay::Gone, PlacePlay::Frame)
    }
}
