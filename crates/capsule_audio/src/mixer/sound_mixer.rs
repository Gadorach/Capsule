use std::time::Duration;

use super::effect_voice::EffectVoice;
use super::source::Playback;
use super::track::Track;
use super::{Effect, Levels, PendingSound, Speech};
use crate::stream::Frame;
use crate::voices::VOICE_COUNT;

/// A change of the volume of the music.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MusicFade {
    /// Share of the volume of the music to reach, from 0 to 1.
    pub share: f32,
    /// How long it takes.
    pub length: Duration,
    /// Whether the music ends once it cannot be heard.
    pub ends: bool,
}

/// Adds up the music, the voices and the short sounds.
#[derive(Debug)]
pub struct SoundMixer {
    playback: Playback,
    levels: Levels,
    is_mono: bool,
    music: Track,
    holds_music: bool,
    voices: [Track; VOICE_COUNT],
    effects: Vec<EffectVoice>,
}

impl SoundMixer {
    /// A silent mixer that gives a number of frames for each second.
    ///
    /// A mixer that `waits` for the sounds that are being read always gives the same frames.
    #[must_use]
    pub fn new(rate: u32, waits: bool) -> Self {
        Self {
            playback: Playback { rate, waits },
            levels: Levels::default(),
            is_mono: false,
            music: Track::new(),
            holds_music: false,
            voices: std::array::from_fn(|_| Track::new()),
            effects: Vec::new(),
        }
    }

    /// Number of frames in a second.
    #[must_use]
    pub const fn rate(&self) -> u32 {
        self.playback.rate
    }

    /// Changes the number of frames in a second.
    pub const fn set_rate(&mut self, rate: u32) {
        self.playback.rate = rate;
    }

    /// How loud each kind of sound is.
    #[must_use]
    pub const fn levels(&self) -> Levels {
        self.levels
    }

    /// Changes how loud each kind of sound is.
    pub const fn set_levels(&mut self, levels: Levels) {
        self.levels = levels;
    }

    /// Gives both sides the same sound, or each its own.
    pub const fn set_mono(&mut self, is_mono: bool) {
        self.is_mono = is_mono;
    }

    /// Plays a piece of music instead of the current one.
    pub fn play_music(&mut self, music: PendingSound, volume: f32) {
        self.music.play(music, volume);
        self.holds_music = false;
    }

    /// Makes the music wait where it is, or go on.
    pub const fn hold_music(&mut self, holds: bool) {
        self.holds_music = holds;
    }

    /// Makes every music wait where it is once it has faded, or go on, whatever is asked of the music meanwhile.
    pub fn rest_music(&mut self, rests: bool, length: Duration) {
        let frames = self.frames(length);
        self.music.wait(rests, frames);
    }

    /// Plays a piece of music once the current one has faded, the new one taking as long to be fully heard.
    pub fn change_music(&mut self, music: PendingSound, volume: f32, length: Duration) {
        let frames = self.frames(length);
        self.music.change(music, volume, frames);
    }

    /// Changes the volume of the music.
    pub fn fade_music(&mut self, fade: MusicFade) {
        let frames = self.frames(fade.length);
        self.music.fade(fade.share, frames, fade.ends);
    }

    /// Makes a voice say something instead of what it says.
    pub fn speak(&mut self, speech: Speech) {
        let Speech {
            channel,
            sound,
            volume,
        } = speech;
        if let Some(voice) = self.voices.get_mut(channel) {
            voice.play(sound, volume);
        }
    }

    /// Ends every voice.
    pub fn silence_voices(&mut self, length: Duration) {
        let frames = self.frames(length);
        for voice in &mut self.voices {
            voice.fade(0.0, frames, true);
        }
    }

    /// Plays a short sound.
    pub fn play_effect(&mut self, effect: Effect) {
        let Effect {
            sound,
            origin,
            mut layers,
        } = effect;
        layers.retain(|layer| {
            let mut others = self.effects.iter();
            let is_taken = others
                .any(|voice| voice.is_on(layer.channel, origin.owner) && voice.priority() > layer.priority);
            !(layer.is_exclusive && is_taken)
        });
        for layer in layers.iter().filter(|layer| layer.is_exclusive) {
            for voice in &mut self.effects {
                if voice.is_on(layer.channel, origin.owner) {
                    voice.cut(self.playback.rate);
                }
            }
        }
        let voices = layers.into_iter();
        self.effects
            .extend(voices.map(|layer| EffectVoice::new(sound, origin, layer)));
    }

    /// Ends a short sound someone makes.
    pub fn end_effect(&mut self, sound: usize, owner: usize) {
        for voice in &mut self.effects {
            if voice.is_from(sound, owner) {
                voice.end(self.playback.rate);
            }
        }
    }

    /// Ends every short sound.
    pub fn end_effects(&mut self) {
        for voice in &mut self.effects {
            voice.end(self.playback.rate);
        }
    }

    /// Writes the next frames.
    pub fn render(&mut self, frames: &mut [Frame]) {
        frames.fill(Frame::default());
        let Levels {
            master,
            music,
            voices,
            effects,
        } = self.levels;
        if !self.holds_music {
            self.music.render(frames, music * master, self.playback);
        }
        for voice in &mut self.voices {
            voice.render(frames, voices * master, self.playback);
        }
        let playback = self.playback;
        self.effects
            .retain_mut(|voice| voice.render(frames, effects * master, playback));
        if self.is_mono {
            for frame in frames.iter_mut() {
                let [left, right] = *frame;
                *frame = [left.midpoint(right); 2];
            }
        }
        for side in frames.as_flattened_mut() {
            *side = side.clamp(-1.0, 1.0);
        }
    }

    fn frames(&self, length: Duration) -> f32 {
        length.as_secs_f32() * self.playback.rate as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mixer::{EffectLayer, EffectOrigin};
    use crate::stream::SoundStream;

    const RATE: u32 = 100;

    /// The same sample again and again.
    #[derive(Debug)]
    struct Steady {
        sample: f32,
        is_mono: bool,
        left: usize,
    }

    impl SoundStream for Steady {
        fn rate(&self) -> u32 {
            RATE
        }

        fn is_mono(&self) -> bool {
            self.is_mono
        }

        fn decode(&mut self, frames: &mut Vec<Frame>) {
            frames.extend(std::iter::repeat_n([self.sample; 2], self.left));
            self.left = 0;
        }
    }

    #[test]
    fn the_music_goes_on_from_where_it_has_waited() {
        let mut mixer = SoundMixer::new(RATE, true);
        mixer.play_music(sound(0.5, false, 3), 1.0);
        let mut heard = |holds: bool| {
            mixer.hold_music(holds);
            let mut frames = [Frame::default(); 2];
            mixer.render(&mut frames);
            frames.map(|frame| frame[0] > 0.0)
        };
        assert_eq!(heard(false), [true, true]);
        assert_eq!(heard(true), [false, false]);
        assert_eq!(heard(false), [true, false]);
    }

    #[test]
    fn the_music_rests_whatever_is_asked_of_it() {
        const FADE: Duration = Duration::from_millis(20);
        let mut mixer = SoundMixer::new(RATE, true);
        mixer.play_music(sound(1.0, false, 100), 1.0);
        assert_eq!(play(&mut mixer, 1), [1.0]);
        mixer.rest_music(true, FADE);
        assert_eq!(play(&mut mixer, 4), [1.0, 0.5, 0.0, 0.0]);
        mixer.rest_music(false, FADE);
        assert_eq!(play(&mut mixer, 2), [0.0, 0.5]);
        mixer.rest_music(true, Duration::ZERO);
        play(&mut mixer, 1);
        mixer.play_music(sound(0.5, false, 5), 1.0);
        mixer.hold_music(false);
        assert_eq!(play(&mut mixer, 2), [0.0; 2]);
        mixer.rest_music(false, FADE);
        assert_eq!(play(&mut mixer, 2), [0.5; 2]);
    }

    #[test]
    fn a_music_that_ends_while_it_rests_is_not_heard_again() {
        const FADE: Duration = Duration::from_millis(20);
        let mut mixer = SoundMixer::new(RATE, true);
        mixer.play_music(sound(1.0, false, 100), 1.0);
        play(&mut mixer, 1);
        mixer.rest_music(true, Duration::ZERO);
        play(&mut mixer, 2);
        mixer.change_music(sound(0.5, false, 100), 1.0, FADE);
        mixer.rest_music(false, FADE);
        assert_eq!(play(&mut mixer, 3), [0.0, 0.25, 0.5]);
    }

    fn sound(sample: f32, is_mono: bool, length: usize) -> PendingSound {
        let (sender, sound) = PendingSound::new();
        let stream = Steady {
            sample,
            is_mono,
            left: length,
        };
        sender.send(Box::new(stream)).expect("the sound is awaited");
        sound
    }

    fn layer(sound: PendingSound) -> EffectLayer {
        EffectLayer {
            sound,
            volume: 1.0,
            pan: 0.0,
            release: Duration::ZERO,
            channel: Some(3),
            is_exclusive: true,
            priority: 0,
        }
    }

    fn effect(sound: usize, layer: EffectLayer) -> Effect {
        Effect {
            sound,
            origin: EffectOrigin::default(),
            layers: vec![layer],
        }
    }

    fn play(mixer: &mut SoundMixer, count: usize) -> Vec<f32> {
        let mut frames = vec![Frame::default(); count];
        mixer.render(&mut frames);
        frames.into_iter().map(|frame| frame[0]).collect()
    }

    #[test]
    fn a_sound_still_being_read_is_silent_until_it_arrives() {
        let mut mixer = SoundMixer::new(RATE, false);
        let (sender, pending) = PendingSound::new();
        mixer.play_music(pending, 1.0);
        assert_eq!(play(&mut mixer, 2), [0.0; 2]);
        let stream = Steady {
            sample: 0.5,
            is_mono: false,
            left: 2,
        };
        sender.send(Box::new(stream)).expect("the music is awaited");
        assert_eq!(play(&mut mixer, 3), [0.5, 0.5, 0.0]);
    }

    #[test]
    fn both_sides_give_the_same_sound_when_the_player_wants_it() {
        let mut mixer = SoundMixer::new(RATE, true);
        mixer.set_mono(true);
        let left = EffectLayer {
            pan: -1.0,
            ..layer(sound(0.5, true, 100))
        };
        mixer.play_effect(effect(0, left));
        let mut frames = [Frame::default(); 2];
        mixer.render(&mut frames);
        let [left, right] = frames[1];
        assert!(left > 0.0);
        assert!((left - right).abs() < f32::EPSILON);
    }

    #[test]
    fn a_music_that_ends_before_it_starts_is_never_heard() {
        let mut mixer = SoundMixer::new(RATE, true);
        mixer.play_music(sound(1.0, false, 100), 1.0);
        mixer.fade_music(MusicFade {
            share: 0.0,
            length: Duration::from_secs(1),
            ends: true,
        });
        assert_eq!(play(&mut mixer, 2), [0.0; 2]);
    }

    #[test]
    fn a_fade_can_end_the_music() {
        let mut mixer = SoundMixer::new(RATE, true);
        mixer.play_music(sound(1.0, false, 100), 1.0);
        assert_eq!(play(&mut mixer, 1), [1.0]);
        mixer.fade_music(MusicFade {
            share: 0.0,
            length: Duration::from_millis(20),
            ends: true,
        });
        assert_eq!(play(&mut mixer, 1), [1.0]);
        mixer.fade_music(MusicFade {
            share: 1.0,
            length: Duration::ZERO,
            ends: false,
        });
        assert_eq!(play(&mut mixer, 3), [0.5, 0.0, 0.0]);
    }

    #[test]
    fn a_music_waits_for_the_end_of_the_one_before_it() {
        const FADE: Duration = Duration::from_millis(20);
        let mut mixer = SoundMixer::new(RATE, true);
        mixer.change_music(sound(1.0, false, 100), 1.0, FADE);
        assert_eq!(play(&mut mixer, 3), [0.0, 0.5, 1.0]);
        mixer.change_music(sound(0.5, false, 100), 1.0, FADE);
        assert_eq!(play(&mut mixer, 3), [1.0, 0.5, 0.0]);
        assert_eq!(play(&mut mixer, 4), [0.0, 0.25, 0.5, 0.5]);
        mixer.change_music(sound(1.0, false, 100), 1.0, FADE);
        mixer.fade_music(MusicFade {
            share: 0.0,
            length: Duration::ZERO,
            ends: true,
        });
        play(&mut mixer, 5);
        assert_eq!(play(&mut mixer, 3), [0.0; 3]);
    }

    #[test]
    fn a_voice_only_cuts_what_is_on_its_channel() {
        let mut mixer = SoundMixer::new(RATE, true);
        let mut say = |channel, sample| {
            mixer.speak(Speech {
                channel,
                sound: sound(sample, false, 100),
                volume: 1.0,
            });
            play(&mut mixer, 1)[0]
        };
        assert_eq!([say(0, 0.5), say(1, 0.25), say(0, 0.125)], [0.5, 0.75, 0.375]);
        assert_eq!(say(VOICE_COUNT, 0.5), 0.375);
    }

    #[test]
    fn an_exclusive_effect_takes_the_channel_unless_another_has_priority() {
        let mut mixer = SoundMixer::new(RATE, true);
        mixer.play_effect(effect(1, layer(sound(0.5, false, 100))));
        assert_eq!(play(&mut mixer, 2), [0.5; 2]);
        let mut important = layer(sound(0.25, false, 100));
        important.priority = 1;
        mixer.play_effect(effect(2, important));
        assert_eq!(play(&mut mixer, 5)[3..], [0.25; 2]);
        mixer.play_effect(effect(3, layer(sound(0.5, false, 100))));
        assert_eq!(play(&mut mixer, 2), [0.25; 2]);
    }

    #[test]
    fn an_effect_ends_for_the_one_who_makes_it() {
        let mut mixer = SoundMixer::new(RATE, true);
        mixer.play_effect(effect(1, layer(sound(0.5, false, 100))));
        mixer.end_effect(1, 7);
        assert_eq!(play(&mut mixer, 2), [0.5; 2]);
        mixer.end_effect(1, 0);
        assert_eq!(play(&mut mixer, 3)[1..], [0.0; 2]);
    }

    #[test]
    fn the_sum_stays_within_what_an_output_accepts() {
        let mut mixer = SoundMixer::new(RATE, true);
        mixer.play_music(sound(0.9, false, 10), 1.0);
        mixer.play_effect(effect(1, layer(sound(0.9, false, 10))));
        assert_eq!(play(&mut mixer, 1), [1.0]);
    }
}
