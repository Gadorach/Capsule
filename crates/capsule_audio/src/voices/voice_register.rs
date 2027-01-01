use serde::{Deserialize, Serialize};

use super::{SpokenVoice, VoiceOrder};

/// Number of characters that can speak at the same time.
pub const VOICE_COUNT: usize = 2;

/// Something being said.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Voice {
    speaker: Option<usize>,
    priority: u32,
    /// Number of the speech.
    number: u64,
    /// Ticks since it started.
    played: u32,
    /// Ticks left, or nothing when it goes on until something cuts it.
    left: Option<u32>,
}

/// Tells who speaks from when to when.
///
/// It only counts the ticks of the game, so that the same orders always give the same voices.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceRegister {
    voices: [Option<Voice>; VOICE_COUNT],
    /// Number of the last speech.
    count: u64,
}

impl VoiceRegister {
    /// Makes someone speak instead of what they say, else over the others, else instead of the oldest voice.
    pub fn speak(&mut self, order: VoiceOrder) -> SpokenVoice {
        self.count += 1;
        let channel = self.place_of(order.speaker);
        self.voices[channel] = Some(Voice {
            speaker: order.speaker,
            priority: order.priority,
            number: self.count,
            played: 0,
            left: order.ticks,
        });
        SpokenVoice {
            number: self.count,
            channel,
            played: 0,
        }
    }

    /// Whether someone would not cut anything as important as what they say.
    #[must_use]
    pub fn can_speak(&self, speaker: Option<usize>, priority: u32) -> bool {
        self.voices[self.place_of(speaker)].is_none_or(|voice| voice.priority < priority)
    }

    /// Start counting an asynchronously loaded clip when it becomes audible.
    /// An obsolete load must not change the channel's new owner. Zero ticks
    /// releases the reservation if the recording could not be read.
    pub fn loaded(&mut self, pending: SpokenVoice, ticks: u32) -> bool {
        let Some(slot) = self.voices.get_mut(pending.channel) else {
            return false;
        };
        let Some(voice) = slot.as_mut().filter(|v| v.number == pending.number) else {
            return false;
        };
        if ticks == 0 {
            *slot = None;
            return false;
        }
        voice.left = Some(ticks);
        voice.played = 0;
        true
    }

    /// Position of the voice someone would take the place of.
    fn place_of(&self, speaker: Option<usize>) -> usize {
        let mut voices = self.voices.iter().flatten();
        let own = voices
            .find(|voice| voice.speaker.is_some() && voice.speaker == speaker)
            .map(|voice| voice.number);
        let number = |voice: &Option<Voice>| voice.map(|voice| voice.number);
        let position = |place| self.voices.iter().position(|voice| number(voice) == place);
        let oldest = || self.voices.iter().map(number).min().flatten();
        own.and_then(|own| position(Some(own)))
            .or_else(|| position(None))
            .or_else(|| position(oldest()))
            .unwrap_or_default()
    }

    /// Ends every voice in some ticks, and at once those that have just been asked for.
    pub fn silence(&mut self, ticks: u32) {
        for place in &mut self.voices {
            place.take_if(|voice| voice.played == 0);
            if let Some(voice) = place {
                voice.left = Some(voice.left.map_or(ticks, |left| left.min(ticks)));
            }
        }
    }

    /// Lets a tick pass.
    pub fn advance(&mut self) {
        for place in &mut self.voices {
            if let Some(voice) = place {
                voice.played = voice.played.saturating_add(1);
                voice.left = voice.left.map(|left| left.saturating_sub(1));
            }
            place.take_if(|voice| voice.left == Some(0));
        }
    }

    /// What is being said.
    pub fn spoken(&self) -> impl Iterator<Item = SpokenVoice> {
        let voices = self.voices.iter().enumerate();
        voices.filter_map(|(channel, voice)| {
            let voice = voice.as_ref()?;
            Some(SpokenVoice {
                number: voice.number,
                channel,
                played: voice.played,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(speaker: usize, priority: u32, ticks: u32) -> VoiceOrder {
        VoiceOrder {
            speaker: Some(speaker),
            priority,
            ticks: Some(ticks),
        }
    }

    fn numbers(register: &VoiceRegister) -> Vec<u64> {
        register.spoken().map(|voice| voice.number).collect()
    }

    #[test]
    fn delayed_recordings_cannot_replace_a_newer_line() {
        let mut register = VoiceRegister::default();
        let old = register.speak(order(1, 3, 60));
        register.advance();
        let new = register.speak(order(1, 255, 60));
        assert!(!register.loaded(old, 1));
        register.advance();
        assert!(register.loaded(new, 2));
        assert_eq!(register.spoken().next().unwrap().played, 0);
        register.advance();
        assert_eq!(numbers(&register), [new.number]);
        register.advance();
        assert!(numbers(&register).is_empty());
        let failed = register.speak(order(2, 3, 60));
        assert!(!register.loaded(failed, 0));
        assert!(numbers(&register).is_empty());
    }

    fn pass(register: &mut VoiceRegister, ticks: u32) {
        (0..ticks).for_each(|_| register.advance());
    }

    #[test]
    fn a_new_voice_takes_the_place_of_the_same_speaker_then_of_the_oldest_one() {
        let mut register = VoiceRegister::default();
        assert_eq!(register.speak(order(1, 0, 100)).channel, 0);
        assert_eq!(register.speak(order(2, 0, 100)).channel, 1);
        register.advance();
        assert_eq!(register.speak(order(1, 0, 100)).channel, 0);
        assert_eq!(numbers(&register), [3, 2]);
        assert_eq!(register.speak(order(3, 0, 100)).channel, 1);
        assert_eq!(numbers(&register), [3, 4]);
        pass(&mut register, 50);
        assert!(register.spoken().all(|voice| voice.played == 50));
    }

    #[test]
    fn nobody_politely_cuts_what_is_as_important() {
        let mut register = VoiceRegister::default();
        register.speak(order(1, 5, 100));
        assert!(!register.can_speak(Some(1), 5));
        assert!(register.can_speak(Some(1), 6));
        assert!(register.can_speak(Some(2), 0));
        register.speak(order(2, 7, 100));
        assert!(register.can_speak(Some(3), 6), "the oldest voice gives its place");
        pass(&mut register, 100);
        assert!(register.can_speak(Some(1), 0));
    }

    #[test]
    fn a_voice_lasts_as_long_as_its_clip() {
        let mut register = VoiceRegister::default();
        register.speak(order(1, 0, 3));
        let endless = VoiceOrder {
            speaker: None,
            priority: 0,
            ticks: None,
        };
        register.speak(endless);
        pass(&mut register, 2);
        assert_eq!(numbers(&register), [1, 2]);
        pass(&mut register, 1);
        assert_eq!(numbers(&register), [2]);
        register.speak(order(3, 0, 0));
        pass(&mut register, 1);
        assert_eq!(
            numbers(&register),
            [2],
            "a clip that cannot be read is never said"
        );
    }

    #[test]
    fn a_silence_shortens_what_is_being_said() {
        let mut register = VoiceRegister::default();
        register.speak(order(1, 0, 100));
        register.advance();
        register.speak(order(2, 0, 100));
        register.silence(5);
        assert_eq!(numbers(&register), [1], "what has not started never does");
        pass(&mut register, 4);
        register.silence(50);
        assert_eq!(numbers(&register), [1]);
        pass(&mut register, 1);
        assert!(numbers(&register).is_empty());
    }
}
