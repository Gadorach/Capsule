use std::fmt;
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait};
use cpal::{Device, SupportedStreamConfig};

use super::{OutputError, Speakers};
use crate::mixer::SoundMixer;

/// The sound output the computer uses by default.
pub struct OutputDevice {
    device: Device,
    settings: SupportedStreamConfig,
}

impl fmt::Debug for OutputDevice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OutputDevice")
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}

impl OutputDevice {
    /// Looks for the output.
    ///
    /// # Errors
    /// Fails when the computer has no output, or when it does not answer.
    pub fn find() -> Result<Self, OutputError> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or(OutputError::NoDevice)?;
        let settings = device.default_output_config().map_err(OutputError::Settings)?;
        Ok(Self { device, settings })
    }

    /// Number of frames in a second.
    #[must_use]
    pub fn rate(&self) -> u32 {
        self.settings.sample_rate()
    }

    /// Plays what a mixer gives until the speakers are dropped.
    ///
    /// # Errors
    /// Fails when the output refuses to play.
    pub fn play(&self, mixer: Arc<Mutex<SoundMixer>>) -> Result<Speakers, OutputError> {
        Speakers::start(&self.device, &self.settings, mixer)
    }
}
