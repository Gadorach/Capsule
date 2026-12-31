use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::SoundName;
use crate::definition::common::DefinitionId;

/// Pieces of music that a screen plays instead of those its script asks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundtrackDefinition {
    /// The screen.
    pub screen: DefinitionId,
    /// What is played, by the number or the identifier of what is asked for.
    pub musics: BTreeMap<String, SoundName>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layer::typed_text;

    #[test]
    fn a_music_is_known_by_its_number_or_its_identifier() {
        let text = "screen = 'garage'\nmusics = { 6 = 24, my_song = 'other_song' }";
        let soundtrack: SoundtrackDefinition = typed_text(text).expect("a valid definition");
        let played = |asked: SoundName| soundtrack.musics.get(&asked.to_string()).cloned();
        assert_eq!(played(SoundName::Number(6)), Some(SoundName::Number(24)));
        let named = |name: &str| SoundName::Named(name.to_owned());
        assert_eq!(played(named("my_song")), Some(named("other_song")));
        assert_eq!(played(SoundName::Number(7)), None);
    }
}
