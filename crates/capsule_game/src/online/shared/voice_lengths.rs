use std::collections::BTreeMap;
use std::time::Duration;

use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::audio::recording_time;

/// Milliseconds that each clip of each voice lasts.
///
/// The discs of two players can have other recordings of the same clips.
/// The clips of the mods in memory are not there, as everybody has the same ones once the game starts.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct VoiceLengths(BTreeMap<DefinitionId, BTreeMap<String, u16>>);

/// Two computers do not have the same clips.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the voices of two computers do not have the same clips")]
pub struct OtherVoices;

impl VoiceLengths {
    /// Looks at every clip of a content.
    pub fn measure(library: &ContentLibrary) -> Self {
        let voices = library.voices.iter().map(|(id, voice)| {
            let clips = voice.clips.iter().map(|(name, clip)| {
                let length = recording_time(library, &clip.file).unwrap_or(Duration::ZERO);
                let length = u16::try_from(length.as_millis()).unwrap_or(u16::MAX);
                (name.clone(), length)
            });
            (id.clone(), clips.collect())
        });
        Self(voices.collect())
    }

    /// The longest of both for each clip, for nobody to hear the end of one under the next one.
    ///
    /// # Errors
    /// Fails when they are not those of the same clips.
    pub fn longest(mut self, others: &Self) -> Result<Self, OtherVoices> {
        let own: Vec<_> = clips_of(&mut self.0).collect();
        let mut others = others.0.iter().flat_map(|(voice, clips)| {
            let clips = clips.iter();
            clips.map(move |(clip, length)| (voice, clip, length))
        });
        for (voice, clip, length) in own {
            let (other_voice, other_clip, other) = others.next().ok_or(OtherVoices)?;
            if (voice, clip) != (other_voice, other_clip) {
                return Err(OtherVoices);
            }
            *length = (*length).max(*other);
        }
        others.next().map_or(Ok(self), |_| Err(OtherVoices))
    }

    /// Makes the clips of a content count for that long, but for those that last no time.
    pub fn give(&self, library: &mut ContentLibrary) {
        let mut lengths = BTreeMap::new();
        let mut unknown = Vec::new();
        for (id, voice) in &mut library.voices {
            let known = self.0.get(id);
            for (name, clip) in &mut voice.clips {
                match known.and_then(|known| known.get(name)) {
                    Some(length) => {
                        clip.length = Some(*length).filter(|length| *length > 0);
                        lengths.insert(clip.file.clone(), clip.length);
                    }
                    None => unknown.push(clip),
                }
            }
        }
        // A mod in memory can say again what the disc says.
        for clip in unknown {
            if let Some(length) = lengths.get(&clip.file) {
                clip.length = *length;
            }
        }
    }
}

fn clips_of(
    voices: &mut BTreeMap<DefinitionId, BTreeMap<String, u16>>,
) -> impl Iterator<Item = (&DefinitionId, &String, &mut u16)> {
    voices.iter_mut().flat_map(|(voice, clips)| {
        let clips = clips.iter_mut();
        clips.map(move |(clip, length)| (voice, clip, length))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clip_lasts_as_long_as_for_the_one_who_hears_it_the_longest() {
        let lengths = |clips: &[(&str, &str, u16)]| {
            let mut lengths = VoiceLengths::default();
            for (voice, clip, length) in clips {
                let voice = voice.parse().expect("a name");
                let clips = lengths.0.entry(voice).or_default();
                clips.insert((*clip).to_owned(), *length);
            }
            lengths
        };
        let own = lengths(&[("fox", "1", 10), ("fox", "2", 0), ("owl", "1", 30)]);
        let longest = own
            .clone()
            .longest(&lengths(&[("fox", "1", 20), ("fox", "2", 0), ("owl", "1", 5)]));
        let expected = lengths(&[("fox", "1", 20), ("fox", "2", 0), ("owl", "1", 30)]);
        assert_eq!(longest, Ok(expected));
        for other in [
            lengths(&[("fox", "1", 10), ("fox", "2", 0)]),
            lengths(&[("fox", "1", 10), ("fox", "2", 0), ("owl", "2", 30)]),
            lengths(&[
                ("fox", "1", 10),
                ("fox", "2", 0),
                ("owl", "1", 30),
                ("owl", "2", 30),
            ]),
        ] {
            assert_eq!(own.clone().longest(&other), Err(OtherVoices));
        }
    }
}
