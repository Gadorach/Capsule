use capsule_disc::bytes::OutOfBounds;
use thiserror::Error;

/// Why a sound of a bank cannot be played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum BankError {
    /// The description of the bank is too short.
    #[error("the description of the bank is too short")]
    Truncated(#[from] OutOfBounds),
    /// The bank has no sound at a position.
    #[error("the bank has {count} sounds, and none at the position {position}")]
    MissingSample {
        /// The position.
        position: usize,
        /// Number of sounds.
        count: usize,
    },
    /// The samples of a sound are not all in the file.
    #[error("the sound {position} ends at the byte {end} of a file of {available}")]
    SamplesOutside {
        /// Position of the sound.
        position: usize,
        /// Where its samples end.
        end: usize,
        /// Size of the file.
        available: usize,
    },
}
