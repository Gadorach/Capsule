use std::collections::VecDeque;

use super::{InputFrame, InputRun};

/// What a computer has played, as long as somebody may need it.
#[derive(Debug, Clone, Default)]
pub struct InputBook {
    /// The first tick that is still there.
    first: u32,
    frames: VecDeque<InputFrame>,
}

/// A computer is too far ahead of the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "a computer has given {} ticks that others do not have",
    InputBook::LONGEST_LEAD
)]
pub struct InputBookError;

/// What a computer has of the ticks of another one, and how much it can be sent at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunRequest {
    /// Ticks the computer has said it had.
    pub heard: u32,
    /// Ticks it has been sent, whether they have come or not.
    pub sent: u32,
    /// Bytes under which the last ticks that were sent go again, in case they are lost.
    pub light: usize,
    /// Most bytes of the ticks.
    pub room: usize,
}

impl InputBook {
    /// Most ticks a computer gives while somebody does not have them, which nobody reaches who waits for the others.
    pub const LONGEST_LEAD: u32 = 600;

    /// The book of a computer whose first ticks are not needed.
    #[must_use]
    pub const fn from_tick(first: u32) -> Self {
        Self {
            first,
            frames: VecDeque::new(),
        }
    }

    /// The number of ticks given since the start.
    #[must_use]
    pub fn count(&self) -> u32 {
        self.first.saturating_add(self.kept())
    }

    /// The number of ticks that are still there.
    #[must_use]
    pub fn kept(&self) -> u32 {
        u32::try_from(self.frames.len()).unwrap_or(u32::MAX)
    }

    /// Whether a tick and all those after it are still there, or are still to come.
    #[must_use]
    pub const fn keeps(&self, tick: u32) -> bool {
        tick >= self.first
    }

    /// Adds what is played during the next tick.
    pub fn push(&mut self, frame: InputFrame) {
        self.frames.push_back(frame);
    }

    /// Checks that the computer waits for somebody who has some of its ticks.
    ///
    /// # Errors
    /// Fails when too many of them have not come there.
    pub fn check_lead(&self, heard: u32) -> Result<(), InputBookError> {
        if self.count().saturating_sub(heard) > Self::LONGEST_LEAD {
            return Err(InputBookError);
        }
        Ok(())
    }

    /// Adds the ticks that are not there yet, and gives them.
    ///
    /// Those that come after a missing one are left, since they are sent again with it.
    pub fn receive(&mut self, ticks: impl IntoIterator<Item = (u32, InputFrame)>) -> Vec<InputFrame> {
        let mut received = Vec::new();
        for (tick, frame) in ticks {
            if tick == self.count() {
                self.push(frame.clone());
                received.push(frame);
            }
        }
        received
    }

    /// The ticks from one of them.
    pub fn ticks_from(&self, tick: u32) -> impl Iterator<Item = &InputFrame> {
        self.frames.range(self.position(tick)..)
    }

    /// The ticks a computer is to be sent, the first of which were sent before as long as they are light.
    #[must_use]
    pub fn run(&self, request: RunRequest) -> InputRun {
        let RunRequest {
            heard,
            sent,
            light,
            room,
        } = request;
        let (oldest, unsent) = (self.position(heard), self.position(sent.max(heard)));
        let mut length: usize = self.frames.range(unsent..).map(InputFrame::written_length).sum();
        let again = self.frames.range(oldest..unsent).rev().take_while(|frame| {
            length += frame.written_length();
            length <= light
        });
        let first = unsent - again.count();
        let ticks = u32::try_from(first).unwrap_or(u32::MAX);
        InputRun::taken(
            self.first.saturating_add(ticks),
            self.frames.range(first..).cloned(),
            room,
        )
    }

    /// Position of a tick among those that are there, or the one after the last.
    fn position(&self, tick: u32) -> usize {
        let position = usize::try_from(tick.saturating_sub(self.first)).unwrap_or(usize::MAX);
        position.min(self.frames.len())
    }

    /// Forgets the ticks before one of them.
    pub fn forget_before(&mut self, tick: u32) {
        let count = self.position(tick);
        self.frames.drain(..count);
        self.first += u32::try_from(count).unwrap_or(u32::MAX);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: usize = 100;

    fn frame(value: u8) -> InputFrame {
        InputFrame::try_from(vec![value]).expect("a tick")
    }

    fn ticks(first: u32, values: &[u8]) -> impl Iterator<Item = (u32, InputFrame)> {
        (first..).zip(values.iter().copied().map(frame))
    }

    fn run(first: u32, values: &[u8]) -> InputRun {
        InputRun::taken(first, values.iter().copied().map(frame), ROOM)
    }

    /// What somebody is sent who has some ticks and has been sent others.
    const fn request(heard: u32, sent: u32) -> RunRequest {
        RunRequest {
            heard,
            sent,
            light: ROOM,
            room: ROOM,
        }
    }

    #[test]
    fn ticks_come_once_and_in_order_whatever_is_lost() {
        let mut book = InputBook::default();
        assert_eq!(book.receive(ticks(0, &[1, 2])), [frame(1), frame(2)]);
        // The third tick is missing.
        assert!(book.receive(ticks(3, &[4])).is_empty());
        assert_eq!(book.receive(ticks(1, &[9, 3, 4])), [frame(3), frame(4)]);
        assert_eq!(book.count(), 4);
        assert_eq!(book.run(request(2, 4)), run(2, &[3, 4]));
        assert!(book.ticks_from(3).eq(&[frame(4)]));
        book.forget_before(3);
        assert_eq!(book.run(request(0, 0)), run(3, &[4]));
        book.forget_before(9);
        assert_eq!((book.count(), book.kept()), (4, 0));
        assert_eq!(book.run(request(4, 4)), run(4, &[]));
        let mut late = InputBook::from_tick(7);
        assert!(late.receive(ticks(6, &[1])).is_empty());
        assert_eq!(late.receive(ticks(6, &[1, 2])), [frame(2)]);
    }

    #[test]
    fn what_was_sent_goes_again_as_long_as_it_is_light() {
        let mut book = InputBook::default();
        book.receive(ticks(0, &[0, 1, 2, 3, 4, 5]));
        let given = |heard, sent, light, room| {
            book.run(RunRequest {
                heard,
                sent,
                light,
                room,
            })
        };
        // Each of these ticks takes two bytes.
        assert_eq!(given(0, 5, 6, ROOM), run(3, &[3, 4, 5]));
        assert_eq!(given(4, 5, 6, ROOM), run(4, &[4, 5]));
        assert_eq!(given(0, 5, 0, ROOM), run(5, &[5]));
        assert_eq!(given(0, 6, 5, ROOM), run(4, &[4, 5]));
        // What is new goes even when it is heavy, as long as there is room.
        assert_eq!(given(0, 1, 4, ROOM), run(1, &[1, 2, 3, 4, 5]));
        assert_eq!(given(0, 1, 4, 4), run(1, &[1, 2]));
        assert_eq!(given(3, 1, 0, ROOM), run(3, &[3, 4, 5]));
    }

    #[test]
    fn a_computer_that_does_not_wait_is_known() {
        let mut book = InputBook::default();
        (0..InputBook::LONGEST_LEAD).for_each(|_| book.push(frame(0)));
        assert_eq!(book.check_lead(0), Ok(()));
        book.push(frame(0));
        assert_eq!(book.check_lead(0), Err(InputBookError));
        assert_eq!(book.check_lead(1), Ok(()));
        // What it has given can be forgotten without any change.
        book.forget_before(500);
        assert_eq!(book.check_lead(0), Err(InputBookError));
        assert_eq!(book.check_lead(u32::MAX), Ok(()));
    }
}
