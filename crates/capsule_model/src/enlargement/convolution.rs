/// A layer of a network, which mixes the features of each pixel and of those around it into other features.
#[derive(Debug, Clone, PartialEq)]
pub struct Convolution {
    /// Number of features it reads for each pixel.
    pub inputs: usize,
    /// Number of features it gives for each pixel.
    pub outputs: usize,
    /// Share of each feature it reads, for each feature it gives, then for each one it reads, then row after row of
    /// the pixels around.
    pub weights: Vec<f32>,
    /// What is added to each feature it gives.
    pub biases: Vec<f32>,
    /// What each feature it gives is multiplied by where it is negative, or nothing when it stays as it is.
    pub slopes: Option<Vec<f32>>,
}

impl Convolution {
    /// Rows, and columns, of the pixels a layer reads for each one it gives.
    pub const SIDE: usize = 3;
}
