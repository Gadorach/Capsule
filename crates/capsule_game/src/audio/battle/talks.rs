use std::collections::VecDeque;

use capsule_simulation::unit::UnitWords;
use serde::{Deserialize, Serialize};

/// Several clips that one voice says one after the other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Talk {
    speaker: i64,
    /// Ticks before the first one.
    delay: u32,
    /// Those that have not started.
    clips: VecDeque<i64>,
}

/// The talks of a battle.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::audio) struct Talks {
    talks: Vec<Talk>,
    /// Whether the battle stands still.
    is_paused: bool,
}

impl Talks {
    /// Starts a talk, unless its speaker has not finished another one.
    pub(in crate::audio) fn start(&mut self, words: &UnitWords) {
        if !self.keep(words.speaker) && !words.clips.is_empty() {
            self.talks.push(Talk {
                speaker: words.speaker,
                delay: words.delay_ticks,
                clips: words.clips.iter().copied().collect(),
            });
        }
    }

    /// Whether a talk keeps a voice from saying anything else, which lasts until its last clip starts.
    pub(in crate::audio) fn keep(&self, speaker: i64) -> bool {
        self.talks.iter().any(|talk| talk.speaker == speaker)
    }

    /// Lets a tick pass, and gives the clip each voice wants to say.
    pub(in crate::audio) fn advance(&mut self) -> Vec<(i64, i64)> {
        if self.is_paused {
            return Vec::new();
        }
        for talk in &mut self.talks {
            talk.delay = talk.delay.saturating_sub(1);
        }
        let ready = self.talks.iter().filter(|talk| talk.delay == 0);
        ready
            .filter_map(|talk| Some((talk.speaker, *talk.clips.front()?)))
            .collect()
    }

    /// Goes on to the next clip of a voice, whose current one has started.
    pub(in crate::audio) fn go_on(&mut self, speaker: i64) {
        for talk in self.talks.iter_mut().filter(|talk| talk.speaker == speaker) {
            talk.clips.pop_front();
        }
        self.talks.retain(|talk| !talk.clips.is_empty());
    }

    /// Stops the talks for a while, or lets them go on.
    pub(in crate::audio) const fn pause(&mut self, is_paused: bool) {
        self.is_paused = is_paused;
    }

    /// Ends the talks.
    pub(in crate::audio) fn clear(&mut self) {
        self.talks.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEAKER: i64 = 18;

    fn talks(delay_ticks: u32, clips: &[i64]) -> Talks {
        let mut talks = Talks::default();
        talks.start(&UnitWords {
            speaker: SPEAKER,
            clips: clips.to_vec(),
            is_talk: true,
            delay_ticks,
        });
        talks
    }

    #[test]
    fn a_talk_says_its_clips_in_order_and_ends_when_the_last_one_starts() {
        let mut talks = talks(0, &[4, 7]);
        assert!(talks.keep(SPEAKER) && !talks.keep(SPEAKER + 1));
        assert_eq!(talks.advance(), [(SPEAKER, 4)]);
        assert_eq!(talks.advance(), [(SPEAKER, 4)], "the voice was busy");
        talks.go_on(SPEAKER);
        assert_eq!(talks.advance(), [(SPEAKER, 7)]);
        talks.go_on(SPEAKER);
        assert!(!talks.keep(SPEAKER) && talks.advance().is_empty());
    }

    #[test]
    fn a_talk_waits_and_a_pause_stops_it() {
        let mut talks = talks(3, &[4]);
        assert!(talks.keep(SPEAKER) && talks.advance().is_empty());
        talks.pause(true);
        assert!((0..5).all(|_| talks.advance().is_empty()));
        talks.pause(false);
        assert!(talks.advance().is_empty());
        assert_eq!(talks.advance(), [(SPEAKER, 4)]);
        talks.clear();
        assert!(talks.advance().is_empty());
    }

    #[test]
    fn a_voice_has_one_talk_at_a_time() {
        let mut talks = talks(0, &[4]);
        talks.start(&UnitWords {
            speaker: SPEAKER,
            clips: vec![9],
            is_talk: true,
            delay_ticks: 0,
        });
        talks.go_on(SPEAKER);
        assert!(!talks.keep(SPEAKER));
    }
}
