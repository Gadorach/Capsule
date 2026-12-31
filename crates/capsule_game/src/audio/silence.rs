use std::sync::{Mutex, PoisonError};

use capsule_audio::mixer::SoundMixer;
use capsule_audio::stream::Frame;

/// Lets what would be heard go on when nobody hears it, so that what is over does not stay in memory.
#[derive(Debug, Default)]
pub(super) struct Silence {
    unheard: Vec<Frame>,
}

impl Silence {
    /// Passes some frames.
    pub(super) fn pass(&mut self, mixer: &Mutex<SoundMixer>, count: usize) {
        self.unheard.resize(count, Frame::default());
        let mut mixer = mixer.lock().unwrap_or_else(PoisonError::into_inner);
        mixer.render(&mut self.unheard);
    }
}
