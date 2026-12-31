use std::path::Path;

use capsule_audio::mixer::SoundMixer;
use capsule_audio::output::{Recorder, RecorderError};
use capsule_audio::stream::Frame;

/// Writes what would be heard to a file, tick after tick.
#[derive(Debug)]
pub(super) struct Recording {
    recorder: Recorder,
    frames: Vec<Frame>,
}

impl Recording {
    pub(super) fn create(path: &Path, rate: u32) -> Result<Self, RecorderError> {
        Ok(Self {
            recorder: Recorder::create(path, rate)?,
            frames: Vec::new(),
        })
    }

    pub(super) fn write(&mut self, mixer: &mut SoundMixer, count: usize) -> Result<(), RecorderError> {
        self.frames.resize(count, Frame::default());
        mixer.render(&mut self.frames);
        self.recorder.write(&self.frames)
    }

    pub(super) fn finish(self) -> Result<(), RecorderError> {
        self.recorder.finish()
    }
}
