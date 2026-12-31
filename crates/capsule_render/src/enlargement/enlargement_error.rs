use std::io;

use thiserror::Error;

/// Why a network cannot make the pictures larger.
#[derive(Debug, Error)]
pub enum EnlargementError {
    /// A layer of the network has more features than the graphics card can keep.
    #[error("a layer of the network gives {features} features for each pixel, which is more than {most}")]
    TooManyFeatures {
        /// Number of its features.
        features: usize,
        /// Largest number of features of a layer.
        most: usize,
    },
    /// The pixels the network gives cannot be shared out among those that are kept.
    #[error("the network makes the pictures {scale} times larger, which is not an even number")]
    UnsuitableScale {
        /// Pixels it gives for each one, on each axis.
        scale: usize,
    },
    /// The system refuses another thread.
    #[error("cannot start the thread that makes the pictures larger")]
    NoThread(#[source] io::Error),
}
