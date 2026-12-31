use capsule_disc::executable::DolExecutableError;
use thiserror::Error;

/// Why a chain of joints cannot be read.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ChainError {
    /// Nothing says how such chains swing.
    #[error("there is no kind of chain `{kind}`")]
    UnknownKind {
        /// Name of the kind.
        kind: String,
    },
    /// The profile of the disc does not say where a table is.
    #[error("the profile of the disc has no table `{table}`")]
    MissingTable {
        /// Name of the table.
        table: String,
    },
    /// The axis of a joint has no meaning.
    #[error("the joint {joint} goes along the unknown axis {axis}")]
    UnknownAxis {
        /// The joint.
        joint: usize,
        /// Number of the axis.
        axis: u8,
    },
    /// The tables of the game cannot be read.
    #[error(transparent)]
    Executable(#[from] DolExecutableError),
}
