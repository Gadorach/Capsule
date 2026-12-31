use std::collections::{BTreeMap, HashMap};

use capsule_content::definition::audio::{VoiceDefinition, VoiceOccasion};
use capsule_content::library::ContentLibrary;
use fastrand::Rng;
use tracing::warn;

use super::table_rows::table_rows;
use super::{SpeechRequest, UnitSpeaker};

/// Table that tells how often the units speak.
const OCCASIONS: &str = "voice_occasions";
/// What the chances are out of.
const CHANCES: u32 = 256;

/// Chooses what the units say.
#[derive(Debug)]
pub(in crate::audio) struct BattleVoices {
    occasions: BTreeMap<String, VoiceOccasion>,
    /// Lines of each voice, by number.
    lines: HashMap<i64, Vec<BTreeMap<String, Vec<String>>>>,
    chance: Rng,
}

/// Something a unit says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::audio) struct ChosenLine {
    /// Number of the voice.
    pub(in crate::audio) speaker: i64,
    /// The clip.
    pub(in crate::audio) clip: String,
    /// Priority over what is being said.
    pub(in crate::audio) priority: u32,
    /// Whether the face of the speaker appears.
    pub(in crate::audio) shows_face: bool,
}

impl BattleVoices {
    /// Reads what can be said, `chance` deciding what is.
    pub(in crate::audio) fn new(library: &ContentLibrary, chance: Rng) -> Self {
        let occasions = table_rows::<VoiceOccasion>(library, OCCASIONS).into_iter();
        let lines = library.voices.values().filter_map(|voice| {
            let VoiceDefinition { number, lines, .. } = voice;
            Some(((*number)?, lines.clone()))
        });
        Self {
            occasions: occasions
                .map(|occasion| (occasion.occasion.clone(), occasion))
                .collect(),
            lines: lines.collect(),
            chance,
        }
    }

    /// What the next choices come from.
    pub(in crate::audio) fn chance(&self) -> u64 {
        self.chance.get_seed()
    }

    /// Chooses as others do whose next choices come from a number.
    pub(in crate::audio) fn take_chance(&mut self, chance: u64) {
        self.chance = Rng::with_seed(chance);
    }

    /// What a unit says, if it says something.
    pub(in crate::audio) fn choose(&mut self, request: &SpeechRequest) -> Option<ChosenLine> {
        let Some(occasion) = self.occasions.get(&request.occasion) else {
            warn!(occasion = %request.occasion, "no occasion to speak has this name");
            return None;
        };
        let UnitSpeaker { leader, borg, manner } = request.speaker;
        let leader = leader.filter(|_| self.chance.u32(0..CHANCES) < occasion.own_voice_chance);
        let speaker = leader.or(borg)?;
        if self.chance.u32(0..CHANCES) >= occasion.chance {
            return None;
        }
        let lines = self.lines.get(&speaker)?.get(manner)?.get(&request.occasion)?;
        let line = match request.variant {
            Some(variant) => lines.get(variant),
            None => self.chance.choice(lines),
        };
        Some(ChosenLine {
            speaker,
            clip: line.filter(|clip| !clip.is_empty())?.clone(),
            priority: occasion.priority,
            shows_face: occasion.shows_face && leader.is_some(),
        })
    }

    /// One of some clips.
    pub(in crate::audio) fn pick(&mut self, clips: &[i64]) -> Option<i64> {
        self.chance.choice(clips).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEADER: i64 = 3;
    const BORG: i64 = 16;

    fn voices(occasion: VoiceOccasion, leader: &[&str], borg: &[&str]) -> BattleVoices {
        let lines = |clips: &[&str]| {
            let clips = clips.iter().map(ToString::to_string).collect();
            vec![BTreeMap::from([(occasion.occasion.clone(), clips)])]
        };
        BattleVoices {
            lines: HashMap::from([(LEADER, lines(leader)), (BORG, lines(borg))]),
            occasions: BTreeMap::from([(occasion.occasion.clone(), occasion)]),
            chance: Rng::with_seed(1),
        }
    }

    fn occasion(chance: u32, own_voice_chance: u32) -> VoiceOccasion {
        VoiceOccasion {
            occasion: "attack".to_owned(),
            chance,
            own_voice_chance,
            priority: 7,
            shows_face: false,
        }
    }

    fn request(leader: Option<i64>, borg: Option<i64>, variant: Option<usize>) -> SpeechRequest {
        SpeechRequest {
            unit: 0,
            speaker: UnitSpeaker {
                leader,
                borg,
                manner: 0,
            },
            occasion: "attack".to_owned(),
            variant,
        }
    }

    fn heard(voices: &mut BattleVoices, request: &SpeechRequest) -> Option<(i64, String)> {
        voices.choose(request).map(|line| (line.speaker, line.clip))
    }

    #[test]
    fn the_leader_or_the_borg_speaks() {
        let both = request(Some(LEADER), Some(BORG), None);
        let mut always = voices(occasion(CHANCES, CHANCES), &["1"], &["2"]);
        assert_eq!(heard(&mut always, &both), Some((LEADER, "1".to_owned())));
        let mut never = voices(occasion(CHANCES, 0), &["1"], &["2"]);
        assert_eq!(heard(&mut never, &both), Some((BORG, "2".to_owned())));
        assert_eq!(heard(&mut never, &request(Some(LEADER), None, None)), None);
    }

    #[test]
    fn a_unit_speaks_as_often_as_its_occasion_says() {
        let mut voices = voices(occasion(CHANCES / 4, 0), &[], &["1", "2"]);
        let request = request(None, Some(BORG), None);
        let count = (0..4000).filter_map(|_| voices.choose(&request)).count();
        assert!((800..1200).contains(&count), "{count}");
    }

    #[test]
    fn a_line_can_be_silent() {
        let mut voices = voices(occasion(CHANCES, 0), &[], &["", "5"]);
        let mut say = |variant| heard(&mut voices, &request(None, Some(BORG), Some(variant)));
        assert_eq!(say(0), None);
        assert_eq!(say(1), Some((BORG, "5".to_owned())));
        assert_eq!(say(2), None);
    }
}
