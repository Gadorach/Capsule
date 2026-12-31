use super::recording::Recording;
use super::silence::Silence;
use super::speaker_output::SpeakerOutput;

/// Where the sounds go.
#[derive(Debug)]
pub(super) enum SoundDestination {
    /// To the speakers.
    Speakers(SpeakerOutput),
    /// To a file.
    Recording(Recording),
    /// Nowhere.
    Silence(Silence),
}
