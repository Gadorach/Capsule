use serde::{Deserialize, Serialize};

/// What the players of a computer do during a tick, which only the game reads.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(try_from = "Vec<u8>", into = "Vec<u8>")]
pub struct InputFrame(Vec<u8>);

/// What the players of a computer do takes too much room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "a tick takes {length} bytes, and at most {} are allowed",
    InputFrame::LONGEST
)]
pub struct InputFrameError {
    /// Its number of bytes.
    pub length: usize,
}

impl InputFrame {
    /// Most bytes of a tick.
    pub const LONGEST: usize = 32;

    /// Bytes it takes in a message, one of which tells how many there are.
    pub(super) const fn written_length(&self) -> usize {
        self.0.len() + 1
    }

    /// The bytes the game has given.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl TryFrom<Vec<u8>> for InputFrame {
    type Error = InputFrameError;

    fn try_from(bytes: Vec<u8>) -> Result<Self, Self::Error> {
        if bytes.len() > Self::LONGEST {
            return Err(InputFrameError { length: bytes.len() });
        }
        Ok(Self(bytes))
    }
}

impl From<InputFrame> for Vec<u8> {
    fn from(frame: InputFrame) -> Self {
        frame.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tick_takes_little_room() {
        assert!(InputFrame::try_from(vec![0; InputFrame::LONGEST]).is_ok());
        assert_eq!(
            InputFrame::try_from(vec![0; 33]),
            Err(InputFrameError { length: 33 })
        );
    }
}
