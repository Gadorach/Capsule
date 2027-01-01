use thiserror::Error;

const WORD_SIZE: usize = 2;
const LENGTH_SHIFT: u16 = 11;
const DISTANCE_MASK: u16 = 0x07ff;
const FIRST_CONTROL_BIT: u16 = 0x8000;

/// Why compressed data could not be expanded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CompressionError {
    /// The data ends before its end marker.
    #[error("the compressed data stops at {offset:#x} without an end marker")]
    Truncated {
        /// Position where more data was expected.
        offset: usize,
    },
    /// A copy refers to data that was not produced yet.
    #[error("the copy at {offset:#x} starts {distance} words back but only {produced} were produced")]
    CopyBeforeStart {
        /// Position of the copy instruction.
        offset: usize,
        /// How far back the copy starts, in words.
        distance: usize,
        /// Words produced so far.
        produced: usize,
    },
}

struct Words<'a> {
    source: &'a [u8],
    offset: usize,
}

impl Words<'_> {
    fn next(&mut self) -> Result<u16, CompressionError> {
        match self.source.get(self.offset..self.offset + WORD_SIZE) {
            Some(&[high, low]) => {
                self.offset += WORD_SIZE;
                Ok(u16::from_be_bytes([high, low]))
            }
            _ => Err(CompressionError::Truncated { offset: self.offset }),
        }
    }
}

/// Expands the game's word-based compression.
///
/// Each control word announces sixteen steps, from its highest bit down: a clear bit copies one word,
/// a set bit reads a code whose upper five bits are a length and whose lower eleven are a distance.
/// A zero length moves the length to the next word, a zero distance writes zeros,
/// and both at zero end the data.
///
/// # Errors
/// Fails when the data is truncated or refers to output that does not exist.
pub fn decompress(source: &[u8]) -> Result<Vec<u8>, CompressionError> {
    let mut words = Words { source, offset: 0 };
    // Keep big-endian bytes throughout. This avoids holding a second full
    // expanded buffer just to put the words back into disc order.
    let mut output = Vec::with_capacity(source.len().saturating_mul(WORD_SIZE));
    let mut control = 0;
    let mut bit = 0;
    loop {
        if bit == 0 {
            control = words.next()?;
            bit = FIRST_CONTROL_BIT;
        }
        let offset = words.offset;
        let word = words.next()?;
        if control & bit == 0 {
            output.extend_from_slice(&word.to_be_bytes());
        } else {
            let distance = usize::from(word & DISTANCE_MASK);
            let length = match word >> LENGTH_SHIFT {
                0 => words.next()?,
                short => short,
            };
            match (distance, length) {
                (0, 0) => break,
                (0, _) => output.resize(output.len() + usize::from(length) * WORD_SIZE, 0),
                _ => {
                    let produced = output.len() / WORD_SIZE;
                    let start = produced
                        .checked_sub(distance)
                        .ok_or(CompressionError::CopyBeforeStart {
                            offset,
                            distance,
                            produced,
                        })?;
                    // A run can overlap its own output. The prefix doubles
                    // with every copy until the complete pattern is present.
                    let start = start * WORD_SIZE;
                    let mut left = usize::from(length) * WORD_SIZE;
                    while left > 0 {
                        let copy = left.min(output.len() - start);
                        output.extend_from_within(start..start + copy);
                        left -= copy;
                    }
                }
            }
        }
        bit >>= 1;
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(words: &[u16]) -> Vec<u8> {
        words.iter().flat_map(|word| word.to_be_bytes()).collect()
    }

    #[test]
    fn literals_runs_and_overlapping_copies_are_expanded() {
        let literal = 0x1234;
        let repeat_three = (3 << LENGTH_SHIFT) | 1;
        let zeros_two = 2 << LENGTH_SHIFT;
        let source = stream(&[0b0111_0000_0000_0000, literal, repeat_three, zeros_two, 0, 0]);
        let expected = stream(&[literal, literal, literal, literal, 0, 0]);
        assert_eq!(decompress(&source), Ok(expected));
    }

    #[test]
    fn long_copies_preserve_word_order_and_end_mid_pattern() {
        let source = stream(&[0x3000, 0x1234, 0xabcd, 2, 257, 0, 0]);
        let expected: Vec<_> = [0x1234, 0xabcd].into_iter().cycle().take(259).collect();
        assert_eq!(decompress(&source), Ok(stream(&expected)));
    }

    #[test]
    fn a_missing_end_marker_is_an_error() {
        let source = stream(&[0, 0x1234]);
        assert_eq!(
            decompress(&source),
            Err(CompressionError::Truncated { offset: 4 })
        );
    }

    #[test]
    fn a_copy_before_the_start_is_an_error() {
        let source = stream(&[FIRST_CONTROL_BIT, (1 << LENGTH_SHIFT) | 4]);
        assert_eq!(
            decompress(&source),
            Err(CompressionError::CopyBeforeStart {
                offset: 2,
                distance: 4,
                produced: 0
            })
        );
    }
}
