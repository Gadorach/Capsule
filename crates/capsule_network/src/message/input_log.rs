use serde::{Deserialize, Serialize};

use super::{SharedData, SharedDataError};
use crate::exchange::InputFrame;

/// What a computer has played during many ticks that follow each other, for somebody who comes into the game late.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputLog {
    first: u32,
    packed: SharedData,
}

/// What somebody has played cannot be given or cannot be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InputLogError {
    /// It cannot be packed or unpacked.
    #[error("what somebody has played cannot be packed")]
    Data(#[from] SharedDataError),
    /// It cannot be written or read.
    #[error("what somebody has played has no meaning")]
    Unreadable(#[from] postcard::Error),
}

impl InputLog {
    /// Most ticks of a log, which go in a message whatever they are.
    pub const LONGEST: usize = 2048;

    /// Packs some ticks from a first one.
    ///
    /// # Errors
    /// Fails when there are too many of them.
    pub fn pack(first: u32, frames: &[InputFrame]) -> Result<Self, InputLogError> {
        let packed = SharedData::pack(&postcard::to_allocvec(frames)?)?;
        Ok(Self { first, packed })
    }

    /// Each tick with what was played during it.
    ///
    /// # Errors
    /// Fails when they are not packed as they should be.
    pub fn unpack(&self) -> Result<impl Iterator<Item = (u32, InputFrame)> + use<>, InputLogError> {
        let frames: Vec<InputFrame> = postcard::from_bytes(&self.packed.unpack()?)?;
        Ok((self.first..=u32::MAX).zip(frames))
    }
}

#[cfg(test)]
mod tests {
    use fastrand::Rng;

    use super::*;

    #[test]
    fn the_longest_log_comes_back() {
        let mut chance = Rng::with_seed(3);
        let frames: Vec<_> = (0..InputLog::LONGEST)
            .map(|_| {
                let bytes: Vec<u8> = (0..InputFrame::LONGEST).map(|_| chance.u8(..)).collect();
                InputFrame::try_from(bytes).expect("a tick")
            })
            .collect();
        let log = InputLog::pack(9, &frames).expect("a log");
        let read: Vec<_> = log.unpack().expect("some ticks").collect();
        assert_eq!((read[0].0, read.len()), (9, frames.len()));
        assert!(read.into_iter().map(|(_, frame)| frame).eq(frames));
    }

    #[test]
    fn anything_else_is_refused() {
        let packed = SharedData::pack(&[200, 1, 7]).expect("a few bytes");
        let log = InputLog { first: 0, packed };
        assert!(matches!(log.unpack().err(), Some(InputLogError::Unreadable(_))));
        let packed = SharedData::try_from(vec![1, 2]).expect("a few bytes");
        let log = InputLog { first: 0, packed };
        assert!(matches!(log.unpack().err(), Some(InputLogError::Data(_))));
    }
}
