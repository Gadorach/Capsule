use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use capsule_audio::mixer::SoundMixer;
use capsule_audio::output::{OutputDevice, OutputError, Speakers};
use tracing::warn;

use super::silence::Silence;

/// Time between two attempts to find the speakers.
const ATTEMPT_INTERVAL: Duration = Duration::from_secs(3);

/// Plays on the speakers, and goes on in silence without them.
#[derive(Debug)]
pub(super) struct SpeakerOutput {
    mixer: Arc<Mutex<SoundMixer>>,
    speakers: Option<Speakers>,
    last_attempt: Instant,
    silence: Silence,
}

impl SpeakerOutput {
    pub(super) fn open(mixer: Arc<Mutex<SoundMixer>>) -> Self {
        let speakers = match start(&mixer) {
            Ok(speakers) => Some(speakers),
            Err(error) => {
                let error = anyhow::Error::from(error);
                warn!("the game has no sound: {error:#}");
                None
            }
        };
        Self {
            mixer,
            speakers,
            last_attempt: Instant::now(),
            silence: Silence::default(),
        }
    }

    /// Passes the frames of a tick when nothing plays them, and looks for the speakers again from time to time.
    pub(super) fn advance(&mut self, count: usize) {
        if self.speakers.as_ref().is_some_and(|speakers| !speakers.is_lost()) {
            return;
        }
        self.speakers = None;
        self.silence.pass(&self.mixer, count);
        if self.last_attempt.elapsed() >= ATTEMPT_INTERVAL {
            self.speakers = start(&self.mixer).ok();
            self.last_attempt = Instant::now();
        }
    }
}

fn start(mixer: &Arc<Mutex<SoundMixer>>) -> Result<Speakers, OutputError> {
    let device = OutputDevice::find()?;
    mixer
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .set_rate(device.rate());
    device.play(Arc::clone(mixer))
}
