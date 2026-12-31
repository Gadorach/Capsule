use safetensors::{Dtype, SafeTensors};

use super::{Convolution, NetworkError};
use crate::DecodeError;
use crate::source::{Decode, SourceFile};

/// Numbers of the colours of a pixel.
const COLOURS: usize = 3;

/// A network that makes pictures larger: a line of layers whose last one tells what to add to the colours of each
/// pixel for those that take its place.
///
/// It is the compact one of Real-ESRGAN, under the names its numbers have there.
#[derive(Debug, Clone, PartialEq)]
pub struct EnlargingNetwork {
    /// Its layers, in the order they come.
    pub layers: Vec<Convolution>,
    /// Pixels it gives for each one of the picture, on each axis.
    pub scale: usize,
}

impl Decode for EnlargingNetwork {
    fn decode(file: &SourceFile<'_>) -> Result<Self, DecodeError> {
        Ok(Self::read(file.content)?)
    }
}

impl EnlargingNetwork {
    /// Reads a network from a file of numbers.
    fn read(content: &[u8]) -> Result<Self, NetworkError> {
        let file = SafeTensors::deserialize(content).map_err(NetworkError::File)?;
        let mut layers = Vec::new();
        let mut inputs = COLOURS;
        let mut position = 0;
        loop {
            let weights = Numbers::read(&file, format!("body.{position}.weight"))?;
            let outputs = weights.shape.first().copied().unwrap_or_default();
            let weights = weights.shaped(&[outputs, inputs, Convolution::SIDE, Convolution::SIDE])?;
            let biases = Numbers::read(&file, format!("body.{position}.bias"))?.shaped(&[outputs])?;
            let slopes = format!("body.{}.weight", position + 1);
            // Only the last layer gives features that are not bent.
            let is_last = file.tensor(&slopes).is_err();
            let slopes = (!is_last).then(|| Numbers::read(&file, slopes)?.shaped(&[outputs]));
            layers.push(Convolution {
                inputs,
                outputs,
                weights,
                biases,
                slopes: slopes.transpose()?,
            });
            if is_last {
                break;
            }
            inputs = outputs;
            position += 2;
        }
        let outputs = layers.last().map_or(0, |layer| layer.outputs);
        let scale = (outputs / COLOURS).isqrt();
        if scale == 0 || scale * scale * COLOURS != outputs {
            return Err(NetworkError::NotAPicture { outputs });
        }
        Ok(Self { layers, scale })
    }

    /// How far around a pixel the picture changes what the network makes of it, in pixels.
    #[must_use]
    pub const fn reach(&self) -> usize {
        self.layers.len() * (Convolution::SIDE / 2)
    }
}

/// Some numbers of a file, under their name.
struct Numbers {
    name: String,
    shape: Vec<usize>,
    numbers: Vec<f32>,
}

impl Numbers {
    fn read(file: &SafeTensors<'_>, name: String) -> Result<Self, NetworkError> {
        let Ok(tensor) = file.tensor(&name) else {
            return Err(NetworkError::MissingNumbers { name });
        };
        if tensor.dtype() != Dtype::F32 {
            let kind = tensor.dtype();
            return Err(NetworkError::WrongNumbers { name, kind });
        }
        let (numbers, _) = tensor.data().as_chunks();
        Ok(Self {
            shape: tensor.shape().to_vec(),
            numbers: numbers.iter().copied().map(f32::from_le_bytes).collect(),
            name,
        })
    }

    /// The numbers, when they are as many as they should be along each axis.
    fn shaped(self, shape: &[usize]) -> Result<Vec<f32>, NetworkError> {
        if self.shape == shape && !self.numbers.is_empty() {
            Ok(self.numbers)
        } else {
            Err(NetworkError::WrongShape {
                name: self.name,
                shape: self.shape,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use safetensors::tensor::TensorView;

    use super::*;

    /// A file with numbers that are all the same, under some names and with some shapes.
    fn file(numbers: &[(&str, &[usize])]) -> Vec<u8> {
        let kept: Vec<_> = numbers
            .iter()
            .map(|(name, shape)| {
                let bytes = 0.5_f32.to_le_bytes().repeat(shape.iter().product());
                (*name, shape.to_vec(), bytes)
            })
            .collect();
        let views = kept.iter().map(|(name, shape, bytes)| {
            let view = TensorView::new(Dtype::F32, shape.clone(), bytes);
            (*name, view.expect("as many numbers as the shape says"))
        });
        safetensors::serialize(views, None).expect("a file")
    }

    const FIRST: [(&str, &[usize]); 3] = [
        ("body.0.weight", &[8, 3, 3, 3]),
        ("body.0.bias", &[8]),
        ("body.1.weight", &[8]),
    ];

    #[test]
    fn a_network_is_read_layer_after_layer() {
        let last: [(&str, &[usize]); 2] = [("body.2.weight", &[12, 8, 3, 3]), ("body.2.bias", &[12])];
        let network = EnlargingNetwork::read(&file(&[FIRST.as_slice(), &last].concat())).expect("a network");
        let shapes: Vec<_> = network
            .layers
            .iter()
            .map(|layer| (layer.inputs, layer.outputs))
            .collect();
        assert_eq!(shapes, [(3, 8), (8, 12)]);
        assert_eq!((network.scale, network.reach()), (2, 2));
        assert_eq!(network.layers[0].slopes, Some(vec![0.5; 8]));
        assert_eq!(network.layers[1].slopes, None);
        assert_eq!(network.layers[1].weights.len(), 12 * 8 * 9);
    }

    #[test]
    fn a_file_that_is_not_such_a_network_is_refused() {
        assert!(matches!(
            EnlargingNetwork::read(b"picture"),
            Err(NetworkError::File(_))
        ));
        let missing = EnlargingNetwork::read(&file(&FIRST));
        assert!(matches!(missing, Err(NetworkError::MissingNumbers { name }) if name == "body.2.weight"));
        let other: [(&str, &[usize]); 2] = [("body.2.weight", &[12, 9, 3, 3]), ("body.2.bias", &[12])];
        let wrong = EnlargingNetwork::read(&file(&[FIRST.as_slice(), &other].concat()));
        assert!(matches!(wrong, Err(NetworkError::WrongShape { name, .. }) if name == "body.2.weight"));
        let odd: [(&str, &[usize]); 2] = [("body.2.weight", &[7, 8, 3, 3]), ("body.2.bias", &[7])];
        let odd = EnlargingNetwork::read(&file(&[FIRST.as_slice(), &odd].concat()));
        assert!(matches!(odd, Err(NetworkError::NotAPicture { outputs: 7 })));
    }
}
