use serde::{Deserialize, Serialize};

use super::InputFrame;

/// What a computer plays during ticks that follow each other.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(try_from = "WrittenRun", into = "WrittenRun")]
pub struct InputRun {
    first: u32,
    frames: Vec<InputFrame>,
}

/// A run as another computer writes it, whatever its length is.
#[derive(Debug, Serialize, Deserialize)]
struct WrittenRun {
    first: u32,
    frames: Vec<InputFrame>,
}

/// Too many ticks are given at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "{count} ticks are given at once, and at most {} are allowed",
    InputRun::LONGEST
)]
pub struct InputRunError {
    /// The number of ticks.
    pub count: usize,
}

impl InputRun {
    /// Most ticks given at once.
    pub const LONGEST: usize = 32;
    /// Bytes a run adds around the ticks it carries.
    pub const WRAPPING: usize = 6;

    /// As many of some ticks as go in some bytes, from a first one.
    #[must_use]
    pub fn taken(first: u32, frames: impl IntoIterator<Item = InputFrame>, room: usize) -> Self {
        let mut length = 0;
        let frames = frames.into_iter().take(Self::LONGEST).take_while(|frame| {
            length += frame.written_length();
            length <= room
        });
        Self {
            first,
            frames: frames.collect(),
        }
    }

    /// Whether no tick is given.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// The tick after the last one.
    #[must_use]
    pub fn end(&self) -> u32 {
        let count = u32::try_from(self.frames.len()).unwrap_or(u32::MAX);
        self.first.saturating_add(count)
    }

    /// Each tick with what is played during it, those that no game reaches being left out.
    pub fn into_ticks(self) -> impl Iterator<Item = (u32, InputFrame)> {
        (self.first..=u32::MAX).zip(self.frames)
    }
}

impl TryFrom<WrittenRun> for InputRun {
    type Error = InputRunError;

    fn try_from(written: WrittenRun) -> Result<Self, Self::Error> {
        let WrittenRun { first, frames } = written;
        if frames.len() > Self::LONGEST {
            return Err(InputRunError { count: frames.len() });
        }
        Ok(Self { first, frames })
    }
}

impl From<InputRun> for WrittenRun {
    fn from(run: InputRun) -> Self {
        Self {
            first: run.first,
            frames: run.frames,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: usize = 330;

    #[test]
    fn a_run_is_short_even_when_it_comes_from_elsewhere() {
        let written = |count| WrittenRun {
            first: 3,
            frames: vec![InputFrame::default(); count],
        };
        let bytes = postcard::to_allocvec(&written(32)).expect("some bytes");
        let run: InputRun = postcard::from_bytes(&bytes).expect("a run");
        assert_eq!(run.into_ticks().map(|(tick, _)| tick).last(), Some(34));
        let bytes = postcard::to_allocvec(&written(33)).expect("some bytes");
        assert!(postcard::from_bytes::<InputRun>(&bytes).is_err());
    }

    #[test]
    fn a_run_ends_with_the_last_number() {
        let run = InputRun::taken(u32::MAX, vec![InputFrame::default(); 2], ROOM);
        assert_eq!(run.end(), u32::MAX);
        assert_eq!(
            run.into_ticks().map(|(tick, _)| tick).collect::<Vec<_>>(),
            [u32::MAX]
        );
    }

    #[test]
    fn a_run_only_has_the_ticks_it_has_room_for() {
        let run = |length| {
            let frame = InputFrame::try_from(vec![7; length]).expect("a tick");
            InputRun::taken(3, vec![frame; InputRun::LONGEST + 1], ROOM)
        };
        assert_eq!(run(4).frames.len(), InputRun::LONGEST);
        assert_eq!(run(InputFrame::LONGEST).frames.len(), 10);
        assert_eq!(run(InputFrame::LONGEST).end(), 13);
    }
}
