use std::fmt;
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use hound::{SampleFormat, WavSpec, WavWriter};

use super::RecorderError;
use crate::stream::Frame;

const CHANNEL_COUNT: u16 = 2;
const BITS_PER_SAMPLE: u16 = i16::BITS as u16;

/// Writes the mixed sounds to a WAV file.
pub struct Recorder {
    path: PathBuf,
    writer: WavWriter<BufWriter<File>>,
}

impl fmt::Debug for Recorder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Recorder")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl Recorder {
    /// Creates the file, which holds a number of frames for each second.
    ///
    /// # Errors
    /// Fails when the file cannot be created.
    pub fn create(path: &Path, rate: u32) -> Result<Self, RecorderError> {
        let settings = WavSpec {
            channels: CHANNEL_COUNT,
            sample_rate: rate,
            bits_per_sample: BITS_PER_SAMPLE,
            sample_format: SampleFormat::Int,
        };
        let writer = WavWriter::create(path, settings).map_err(|source| RecorderError {
            path: path.to_owned(),
            source,
        })?;
        Ok(Self {
            path: path.to_owned(),
            writer,
        })
    }

    /// Adds frames to the file.
    ///
    /// # Errors
    /// Fails when the file cannot be written.
    pub fn write(&mut self, frames: &[Frame]) -> Result<(), RecorderError> {
        for side in frames.as_flattened() {
            let sample = (side * f32::from(i16::MAX)).round() as i16;
            self.writer.write_sample(sample).map_err(|source| RecorderError {
                path: self.path.clone(),
                source,
            })?;
        }
        Ok(())
    }

    /// Completes the file.
    ///
    /// # Errors
    /// Fails when the file cannot be written.
    pub fn finish(self) -> Result<(), RecorderError> {
        let Self { path, writer } = self;
        writer.finalize().map_err(|source| RecorderError { path, source })
    }
}
