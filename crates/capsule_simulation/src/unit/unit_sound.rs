use capsule_content::definition::audio::SoundName;
use capsule_script::convert::texts;
use rhai::serde::from_dynamic;
use rhai::{Dynamic, ImmutableString};

use super::UnitWords;

const SOUND: &str = "the number or the identifier of a sound";
const HELD: &str = "the name of a held sound, or a list of names";
const WORDS: &str = "a list of tables with a speaker and its clips";

/// Something a unit is heard doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnitSound {
    /// A short sound.
    Played {
        /// The sound.
        sound: SoundName,
        /// Whether the player who is this unit hears it from close by.
        is_near: bool,
    },
    /// A sound that goes on as long as each tick asks for it, by its name.
    Held(ImmutableString),
    /// A sound that starts again if it goes on, by its name.
    Restarted(ImmutableString),
    /// Something it says, by the occasion.
    Said(ImmutableString),
    /// Something it says with a voice that is not the one of the other borgs.
    Words(UnitWords),
}

impl UnitSound {
    /// A short sound that nobody hears from close by.
    pub(crate) const fn far(sound: SoundName) -> Self {
        Self::Played {
            sound,
            is_near: false,
        }
    }

    /// The short sound a script asks for, if it asks for one.
    pub(crate) fn asked(value: &Dynamic, is_near: bool) -> Result<Option<Self>, &'static str> {
        if value.is_unit() {
            return Ok(None);
        }
        let sound: SoundName = from_dynamic(value).map_err(|_| SOUND)?;
        Ok(Some(Self::Played { sound, is_near }))
    }

    /// The words a script asks for, in the order of their importance.
    pub(crate) fn asked_words(value: &Dynamic) -> Result<Vec<Self>, &'static str> {
        if value.is_unit() {
            return Ok(Vec::new());
        }
        let words: Vec<UnitWords> = from_dynamic(value).map_err(|_| WORDS)?;
        Ok(words.into_iter().map(Self::Words).collect())
    }

    /// The sounds a script asks to hold: one name, a list of them, or nothing.
    pub(crate) fn asked_to_hold(value: Dynamic) -> Result<Vec<Self>, &'static str> {
        let names = texts(value).map_err(|_| HELD)?;
        Ok(names.into_iter().map(Self::Held).collect())
    }
}

#[cfg(test)]
mod tests {
    use rhai::{Array, Map};

    use super::*;

    #[test]
    fn a_script_asks_for_a_number_an_identifier_or_nothing() {
        let asked = |value: Dynamic| UnitSound::asked(&value, false);
        let played = |sound| {
            Ok(Some(UnitSound::Played {
                sound,
                is_near: false,
            }))
        };
        assert_eq!(asked(30_i64.into()), played(SoundName::Number(30)));
        assert_eq!(asked("jump".into()), played(SoundName::Named("jump".to_owned())));
        assert_eq!(asked(Dynamic::UNIT), Ok(None));
        assert!(asked(true.into()).is_err());
    }

    #[test]
    fn a_script_gives_a_voice_its_words() {
        let words = Map::from([
            ("speaker".into(), 18_i64.into()),
            ("clips".into(), Dynamic::from(vec![Dynamic::from_int(4)])),
        ]);
        let said = UnitWords {
            speaker: 18,
            clips: vec![4],
            is_talk: false,
            delay_ticks: 0,
        };
        let asked: Array = vec![words.into()];
        assert_eq!(
            UnitSound::asked_words(&asked.into()),
            Ok(vec![UnitSound::Words(said)])
        );
        assert_eq!(UnitSound::asked_words(&Dynamic::UNIT), Ok(Vec::new()));
        assert!(UnitSound::asked_words(&4_i64.into()).is_err());
    }

    #[test]
    fn a_script_holds_one_sound_several_or_none() {
        let held = |names: &[&str]| {
            let names = names.iter().map(|name| UnitSound::Held((*name).into()));
            Ok(names.collect::<Vec<_>>())
        };
        let several: Array = vec!["charge".into(), "power".into()];
        assert_eq!(UnitSound::asked_to_hold("charge".into()), held(&["charge"]));
        assert_eq!(
            UnitSound::asked_to_hold(several.into()),
            held(&["charge", "power"])
        );
        assert_eq!(UnitSound::asked_to_hold(Dynamic::UNIT), held(&[]));
        assert!(UnitSound::asked_to_hold(3_i64.into()).is_err());
    }
}
