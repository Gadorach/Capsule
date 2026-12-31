use safetensors::{Dtype, SafeTensorError};
use thiserror::Error;

/// Why a file is not a network that makes pictures larger.
#[derive(Debug, Error)]
pub enum NetworkError {
    /// The file is not one of numbers.
    #[error("the file is not a safetensors one")]
    File(#[source] SafeTensorError),
    /// A layer lacks some of its numbers.
    #[error("the network has no `{name}`")]
    MissingNumbers {
        /// Name of the missing numbers.
        name: String,
    },
    /// The numbers of a layer are not those of 32 bits.
    #[error("the numbers of `{name}` are {kind:?} and not F32")]
    WrongNumbers {
        /// Name of the numbers.
        name: String,
        /// What they are.
        kind: Dtype,
    },
    /// The numbers of a layer do not follow those of the layer before.
    #[error("the shape of `{name}` is {shape:?}, which does not follow the layer before")]
    WrongShape {
        /// Name of the numbers.
        name: String,
        /// Their numbers along each axis.
        shape: Vec<usize>,
    },
    /// What the last layer gives is not a larger picture.
    #[error(
        "the network gives {outputs} features for each pixel, which are not the colours of a larger picture"
    )]
    NotAPicture {
        /// Number of features of the last layer.
        outputs: usize,
    },
}
