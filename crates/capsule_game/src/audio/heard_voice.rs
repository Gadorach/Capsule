use std::time::Duration;

use capsule_content::definition::audio::{MouthStep, SoundName};
use serde::{Deserialize, Serialize};

/// Something being said, as the screens know it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HeardVoice {
    /// Number of the speech, the ones that have started before having smaller numbers.
    pub number: u64,
    /// Position of the voice among those that can be heard together.
    pub channel: usize,
    /// Whose voice it is, by its number when it has one.
    pub speaker: SoundName,
    /// Position in the battle of the unit that speaks, if one does.
    pub unit: Option<usize>,
    /// Whether the face of the speaker appears.
    pub shows_face: bool,
    /// Number of the drawing of the mouth, or nothing when it is not known.
    pub mouth: Option<u32>,
}

/// What is known of something being said from its start.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SpeechNote {
    /// Number of the speech.
    pub(super) number: u64,
    /// Whose voice it is, by its number when it has one.
    pub(super) speaker: SoundName,
    /// Position in the battle of the unit that speaks, if one does.
    pub(super) unit: Option<usize>,
    /// Whether the face of the speaker appears.
    pub(super) shows_face: bool,
    /// How the mouth moves.
    pub(super) mouth: Vec<MouthStep>,
}

impl SpeechNote {
    /// The speech some time after its start.
    pub(super) fn at(&self, channel: usize, played: Duration) -> HeardVoice {
        let mut steps = self.mouth.iter().rev();
        let step = steps.find(|step| step.time <= played.as_secs_f64());
        HeardVoice {
            number: self.number,
            channel,
            speaker: self.speaker.clone(),
            unit: self.unit,
            shows_face: self.shows_face,
            mouth: step.or(self.mouth.first()).map(|step| step.picture),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mouth_follows_the_time() {
        let step = |time, picture| MouthStep { time, picture };
        let mut note = SpeechNote {
            number: 1,
            speaker: SoundName::Number(3),
            unit: None,
            shows_face: true,
            mouth: vec![step(0.1, 0), step(0.5, 2), step(1.0, 1)],
        };
        let mouth = |note: &SpeechNote, time| note.at(0, Duration::from_millis(time)).mouth;
        assert_eq!(
            [0, 100, 499, 500, 9000].map(|time| mouth(&note, time)),
            [Some(0), Some(0), Some(0), Some(2), Some(1)]
        );
        note.mouth.clear();
        assert_eq!(mouth(&note, 500), None);
    }
}
