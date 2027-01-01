use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use capsule_content::definition::audio::{RecordingDefinition, SoundDefinition, SoundName, VoiceClip};
use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;

use capsule_simulation::sound::SpeechNote;

/// Finds what the orders name.
#[derive(Debug)]
pub(super) struct SoundBook {
    library: Arc<ContentLibrary>,
    musics: NumberIndex,
    jingles: NumberIndex,
    voices: NumberIndex,
    sounds: NumberIndex,
}

impl SoundBook {
    pub(super) fn new(library: Arc<ContentLibrary>) -> Self {
        Self {
            musics: NumberIndex::new(&library.musics, |music| music.number),
            jingles: NumberIndex::new(&library.jingles, |jingle| jingle.number),
            voices: NumberIndex::new(&library.voices, |voice| voice.number),
            sounds: NumberIndex::new(&library.sounds, |sound| sound.number),
            library,
        }
    }

    pub(super) fn music(&self, name: &SoundName) -> Option<&RecordingDefinition> {
        let (_, music) = self.musics.find(&self.library.musics, name)?;
        Some(music)
    }

    pub(super) fn jingle(&self, name: &SoundName) -> Option<&RecordingDefinition> {
        let (_, jingle) = self.jingles.find(&self.library.jingles, name)?;
        Some(jingle)
    }

    /// Something someone says, with the voice of the one they are like when they have none.
    pub(super) fn clip(&self, speaker: &SoundName, clip: &SoundName) -> Option<BookClip> {
        let voices = &self.library.voices;
        let own = self.voices.find(voices, speaker);
        let number = own.and_then(|(_, voice)| voice.number);
        let (position, voice) = own.or_else(|| {
            let SoundName::Named(name) = speaker else {
                return None;
            };
            let number = self.library.look_alike(&name.parse().ok()?)?;
            self.voices.find(voices, &SoundName::Number(number))
        })?;
        Some(BookClip {
            position,
            speaker: number.map_or_else(|| speaker.clone(), SoundName::Number),
            clip: voice.clips.get(&clip.to_string())?.clone(),
        })
    }

    /// A short sound, and its position among them.
    pub(super) fn sound(&self, name: &SoundName) -> Option<(usize, &SoundDefinition)> {
        self.sounds.find(&self.library.sounds, name)
    }

    /// The position of a short sound among them.
    pub(super) fn sound_position(&self, id: &DefinitionId) -> Option<usize> {
        position(&self.library.sounds, id)
    }
}

/// Something someone says.
#[derive(Debug)]
pub(super) struct BookClip {
    /// Position of the speaker among those who speak.
    pub(super) position: usize,
    /// Whose voice it is, by its number when it has one.
    speaker: SoundName,
    /// The clip.
    pub(super) clip: VoiceClip,
}

impl BookClip {
    /// What is known of a speech that plays the clip.
    pub(super) fn note(self, number: u64, unit: Option<usize>, shows_face: bool) -> SpeechNote {
        SpeechNote {
            number,
            speaker: self.speaker,
            unit,
            shows_face,
            mouth: self.clip.mouth,
        }
    }
}

/// Definitions by their number in the game.
#[derive(Debug)]
struct NumberIndex(HashMap<i64, DefinitionId>);

impl NumberIndex {
    fn new<T>(definitions: &BTreeMap<DefinitionId, T>, number: impl Fn(&T) -> Option<i64>) -> Self {
        let numbers = definitions
            .iter()
            .filter_map(|(id, definition)| Some((number(definition)?, id.clone())));
        Self(numbers.collect())
    }

    /// The definition an order names, and its position among them.
    fn find<'a, T>(
        &self,
        definitions: &'a BTreeMap<DefinitionId, T>,
        name: &SoundName,
    ) -> Option<(usize, &'a T)> {
        let named: DefinitionId;
        let id = match name {
            SoundName::Number(number) => self.0.get(number)?,
            SoundName::Named(name) => {
                named = name.parse().ok()?;
                &named
            }
        };
        Some((position(definitions, id)?, definitions.get(id)?))
    }
}

fn position<T>(definitions: &BTreeMap<DefinitionId, T>, id: &DefinitionId) -> Option<usize> {
    definitions.keys().position(|known| known == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_definition_is_found_by_its_number_or_its_identifier() {
        let id = |text: &str| text.parse::<DefinitionId>().expect("a valid identifier");
        let definitions = BTreeMap::from([(id("music_05"), Some(5)), (id("my_song"), None)]);
        let index = NumberIndex::new(&definitions, |number| *number);
        let find = |name: SoundName| index.find(&definitions, &name).map(|(position, _)| position);
        assert_eq!(find(SoundName::Number(5)), Some(0));
        assert_eq!(find(SoundName::Named("my_song".to_owned())), Some(1));
        assert_eq!(find(SoundName::Number(6)), None);
        assert_eq!(find(SoundName::Named("Another song".to_owned())), None);
    }
}
