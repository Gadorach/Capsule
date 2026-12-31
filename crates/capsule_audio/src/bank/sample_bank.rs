use std::sync::Arc;

use capsule_disc::bytes::ByteView;

use super::sample_information::SampleInformation;
use super::{BankError, SampleStream};

/// Position, in the header, of the position of the records of the sounds.
const INFORMATION_CHUNK_FIELD: usize = 0x1c;
/// Position, in a chunk, of the number of its last record.
const LAST_RECORD_FIELD: usize = 0x08;
const RECORDS_FIELD: usize = 0x10;

/// The sounds of a bank: a file that describes them, and one that holds their samples.
#[derive(Debug, Clone)]
pub struct SampleBank {
    samples: Arc<[u8]>,
    sounds: Vec<SampleInformation>,
}

impl SampleBank {
    /// Reads the description of the sounds.
    ///
    /// # Errors
    /// Fails when the description is too short.
    pub fn parse(description: &[u8], samples: Arc<[u8]>) -> Result<Self, BankError> {
        let header = ByteView::new(description);
        let chunk = header.tail(header.size(INFORMATION_CHUNK_FIELD)?)?;
        let count = chunk.size(LAST_RECORD_FIELD)? + 1;
        let sounds = (0..count)
            .map(|index| {
                let record = RECORDS_FIELD + index * SampleInformation::SIZE;
                SampleInformation::read(chunk.tail(record)?)
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { samples, sounds })
    }

    /// Starts a sound, by its position in the bank.
    ///
    /// # Errors
    /// Fails when the bank has no such sound, or not all its samples.
    pub fn open(&self, position: usize) -> Result<SampleStream, BankError> {
        let count = self.sounds.len();
        let sound = self.sounds.get(position);
        let sound = sound.ok_or(BankError::MissingSample { position, count })?;
        let end = SampleStream::end(sound);
        if end > self.samples.len() {
            return Err(BankError::SamplesOutside {
                position,
                end,
                available: self.samples.len(),
            });
        }
        Ok(SampleStream::new(Arc::clone(&self.samples), *sound))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stream::SoundStream as _;

    /// A bank with one sound of two blocks, all its samples having the code 1 and a scale of 2.
    fn bank(repeats: bool, last: u32) -> SampleBank {
        let mut description = vec![0; 0x20 + RECORDS_FIELD + SampleInformation::SIZE];
        description[0x1c..0x20].copy_from_slice(&0x20_u32.to_be_bytes());
        let record = 0x20 + RECORDS_FIELD;
        let mut write = |at: usize, value: u32| {
            description[record + at..record + at + 4].copy_from_slice(&value.to_be_bytes());
        };
        write(0x00, 8);
        write(0x0c, 32_000);
        write(0x10, u32::from(repeats) << 16);
        write(0x14, 16 + 2);
        write(0x18, last);
        write(0x1c, 2);
        // The second filter gives back the last sample.
        write(0x24, 2048 << 16);
        let mut samples = vec![0; 8];
        samples.extend([0x11; 16]);
        SampleBank::parse(&description, samples.into()).expect("a bank")
    }

    #[test]
    fn a_sample_adds_to_the_one_before() {
        let mut frames = Vec::new();
        let mut stream = bank(false, 16 + 4).open(0).expect("a stream");
        for _ in 0..3 {
            stream.decode(&mut frames);
        }
        let samples: Vec<_> = frames.iter().map(|frame| (frame[0] * 32768.0) as i32).collect();
        assert_eq!(samples, (1..=17).map(|step| step * 2).collect::<Vec<_>>());
    }

    #[test]
    fn a_sound_that_repeats_never_ends() {
        let mut frames = Vec::new();
        let mut stream = bank(true, 31).open(0).expect("a stream");
        for _ in 0..4 {
            stream.decode(&mut frames);
        }
        assert_eq!(frames.len(), 4 * 14);
        // The repeated part starts from the history of its own.
        assert_eq!(frames[14 + 14], [2.0 / 32768.0; 2]);
    }

    #[test]
    fn a_sound_outside_the_file_is_an_error() {
        let outside = bank(false, 32 + 2).open(0).map(|_| ());
        assert_eq!(
            outside,
            Err(BankError::SamplesOutside {
                position: 0,
                end: 26,
                available: 24
            })
        );
        let missing = bank(false, 31).open(1).map(|_| ());
        assert_eq!(
            missing,
            Err(BankError::MissingSample {
                position: 1,
                count: 1
            })
        );
    }
}
