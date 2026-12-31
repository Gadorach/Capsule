use capsule_model::enlargement::Convolution;

/// Features that are read or given at once.
const GROUP: usize = 4;
/// Groups of features that a layer gives at once.
const BLOCK: usize = 4;
/// Largest number of blocks a layer can give.
const MOST_BLOCKS: usize = 4;
/// What multiplies the negative features of a layer that does not bend them.
const STRAIGHT: f32 = 1.0;

/// The numbers of a layer in the order the graphics card reads them, the features being completed with nothing.
#[derive(Debug, PartialEq)]
pub(super) struct LayerNumbers {
    /// Groups of features it reads for each pixel.
    pub(super) input_groups: usize,
    /// Blocks of groups it gives for each pixel.
    pub(super) output_blocks: usize,
    /// Pixel after pixel around the one it gives, then group after group it reads, a matrix for each one it gives.
    pub(super) weights: Vec<[[f32; GROUP]; GROUP]>,
    /// What is added to each group it gives, then what multiplies it where it is negative.
    pub(super) bends: Vec<[[f32; GROUP]; 2]>,
}

impl LayerNumbers {
    /// Largest number of features a layer can give.
    pub(super) const MOST_FEATURES: usize = MOST_BLOCKS * Self::BLOCK_FEATURES;
    /// Features of a block.
    const BLOCK_FEATURES: usize = BLOCK * GROUP;

    /// Prepares a layer that comes after one that gives `input_groups` groups of features.
    pub(super) fn new(layer: &Convolution, input_groups: usize) -> Self {
        let around = Convolution::SIDE * Convolution::SIDE;
        let output_blocks = layer.outputs.div_ceil(Self::BLOCK_FEATURES);
        let output_groups = output_blocks * BLOCK;
        let weight = |output: usize, input: usize, neighbour: usize| {
            if output < layer.outputs && input < layer.inputs {
                layer.weights[(output * layer.inputs + input) * around + neighbour]
            } else {
                0.0
            }
        };
        let mut weights = Vec::with_capacity(around * input_groups * output_groups);
        for neighbour in 0..around {
            for input in (0..input_groups).map(|group| group * GROUP) {
                for output in (0..output_groups).map(|group| group * GROUP) {
                    weights.push(std::array::from_fn(|column| {
                        std::array::from_fn(|row| weight(output + row, input + column, neighbour))
                    }));
                }
            }
        }
        let numbers = |numbers: &[f32], group: usize, missing: f32| {
            std::array::from_fn(|place| numbers.get(group * GROUP + place).copied().unwrap_or(missing))
        };
        let slopes = layer.slopes.as_deref().unwrap_or_default();
        let bend = |group| {
            [
                numbers(&layer.biases, group, 0.0),
                numbers(slopes, group, STRAIGHT),
            ]
        };
        Self {
            input_groups,
            output_blocks,
            weights,
            bends: (0..output_groups).map(bend).collect(),
        }
    }

    /// Groups of features it gives for each pixel.
    pub(super) const fn output_groups(&self) -> usize {
        self.output_blocks * BLOCK
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_are_grouped_by_four() {
        let layer = Convolution {
            inputs: 3,
            outputs: 5,
            weights: (0..135_u16).map(f32::from).collect(),
            biases: vec![1.0, 2.0, 3.0, 4.0, 5.0],
            slopes: None,
        };
        let numbers = LayerNumbers::new(&layer, 1);
        assert_eq!((numbers.output_blocks, numbers.output_groups()), (1, 4));
        assert_eq!(numbers.weights.len(), 9 * 4);
        // Each output has the nine numbers of each of its three inputs.
        let red = [0.0, 27.0, 54.0, 81.0];
        assert_eq!(numbers.weights[0][0], red);
        assert_eq!(numbers.weights[0][2], red.map(|number| number + 18.0));
        assert_eq!(numbers.weights[0][3], [0.0; 4]);
        assert_eq!(numbers.weights[1][1], [117.0, 0.0, 0.0, 0.0]);
        assert_eq!(numbers.weights[2 * 4][0], red.map(|number| number + 2.0));
        assert_eq!(numbers.bends[1], [[5.0, 0.0, 0.0, 0.0], [1.0; 4]]);
    }
}
