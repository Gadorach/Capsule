use std::io::Read;
use std::time::Duration;

use super::{RecordingError, open_recording};
use crate::adx::{AdxHeader, AdxStream};

/// Bytes that are enough for what a file says about itself.
const HEAD_SIZE: u64 = 0x40;

/// Time a recording lasts when it is played once, or nothing when it repeats a part without end.
///
/// Only the first bytes of a file of the disc are read.
///
/// # Errors
/// Fails when the file cannot be read, is damaged or is of another kind.
pub fn recording_length(mut file: impl Read) -> Result<Option<Duration>, RecordingError> {
    let mut bytes = Vec::new();
    file.by_ref().take(HEAD_SIZE).read_to_end(&mut bytes)?;
    if AdxStream::recognises(&bytes) {
        let header = AdxHeader::parse(&bytes)?;
        let length = length(header.frame_count, header.rate);
        return Ok(header.repeat.is_none().then_some(length));
    }
    file.read_to_end(&mut bytes)?;
    let mut stream = open_recording(bytes.into(), None)?;
    let mut count = 0_u64;
    let mut frames = Vec::new();
    loop {
        stream.decode(&mut frames);
        if frames.is_empty() {
            return Ok(Some(length(count, stream.rate())));
        }
        count += frames.len() as u64;
        frames.clear();
    }
}

fn length(frames: u64, rate: u32) -> Duration {
    Duration::from_secs_f64(frames as f64 / f64::from(rate))
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use hound::{SampleFormat, WavSpec, WavWriter};

    use super::*;

    const RATE: u32 = 8_000;

    /// The first bytes of a file of the disc.
    fn head(frames: u32, repeat: Option<(u32, u32)>) -> Vec<u8> {
        let mut file = vec![0; 0x34];
        file[..8].copy_from_slice(&[0x80, 0, 0, 0x30, 3, 18, 4, 1]);
        file[0x08..0x0c].copy_from_slice(&RATE.to_be_bytes());
        file[0x0c..0x10].copy_from_slice(&frames.to_be_bytes());
        if let Some((start, end)) = repeat {
            file[0x16..0x18].copy_from_slice(&1_u16.to_be_bytes());
            file[0x1c..0x20].copy_from_slice(&start.to_be_bytes());
            file[0x24..0x28].copy_from_slice(&end.to_be_bytes());
        }
        file
    }

    #[test]
    fn a_file_of_the_disc_says_how_long_it_is() {
        let length = |file: Vec<u8>| recording_length(file.as_slice()).expect("a length");
        assert_eq!(length(head(4_000, None)), Some(Duration::from_millis(500)));
        assert_eq!(length(head(4_000, Some((0, 100)))), None);
    }

    #[test]
    fn the_file_of_a_mod_is_as_long_as_what_it_holds() {
        let mut file = Cursor::new(Vec::new());
        let format = WavSpec {
            channels: 1,
            sample_rate: RATE,
            bits_per_sample: 16,
            sample_format: SampleFormat::Int,
        };
        let mut writer = WavWriter::new(&mut file, format).expect("a file");
        (0..2_000_i16).for_each(|sample| writer.write_sample(sample).expect("a sample"));
        writer.finalize().expect("a whole file");
        let length = recording_length(file.get_ref().as_slice()).expect("a length");
        assert_eq!(length, Some(Duration::from_millis(250)));
    }

    #[test]
    fn another_kind_of_file_has_no_length() {
        assert!(recording_length([0x55; 4096].as_slice()).is_err());
    }
}
