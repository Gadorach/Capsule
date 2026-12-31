use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use anyhow::Context as _;
use capsule_audio::mixer::{
    Effect, EffectLayer, EffectOrigin, Levels, MusicFade, PendingSound, SoundMixer, Speech,
};
use capsule_audio::output::RecorderError;
use capsule_audio::voices::{VoiceOrder, VoiceRegister};
use capsule_content::definition::audio::{SoundDefinition, SoundName};
use capsule_content::library::ContentLibrary;
use capsule_screen::board::{SoundMix, SoundOrder};
use capsule_simulation::unit::{UnitSound, UnitWords};
use fastrand::Rng;
use tracing::{debug, trace, warn};

use super::battle::{BattleVoices, HeldChange, HeldSounds, SpeechRequest, Talks, UnitRequest};
use super::heard_voice::{HeardVoice, SpeechNote};
use super::recording::Recording;
use super::recording_lengths::{RecordingLengths, length_in_ticks};
use super::silence::Silence;
use super::sound_book::{BookClip, SoundBook};
use super::sound_clock::SoundClock;
use super::sound_destination::SoundDestination;
use super::sound_loader::SoundLoader;
use super::sound_request::SoundRequest;
use super::sounds_past::SoundsPast;
use super::speaker_output::SpeakerOutput;

/// Frames in a second of a file, which are also those of the recordings of the disc.
const RECORDING_RATE: u32 = 44_100;

/// How loud the sound of the films and the music of the player are, from 0 to 1.
const FULL_VOLUME: f32 = 1.0;

/// Share of the volume of the music during a pause.
const HUSHED_SHARE: f32 = 0.25;
/// Ticks the change takes at the beginning and at the end of a pause.
const HUSH_TICKS: u32 = 30;

/// Whose channels the short sounds of the interface take.
const INTERFACE: usize = 0;
/// Whose channels the ones of the first unit are, those of the others following.
const FIRST_UNIT: usize = 1;
/// Priority of what the screens make someone say, over everything the units say.
const ORDERED_PRIORITY: u32 = 255;
/// Priority of what a unit says with a voice of its own, over everything else that the units say.
const WORDS_PRIORITY: u32 = 254;

/// Plays what the game orders.
#[derive(Debug)]
pub struct GameSounds {
    book: SoundBook,
    loader: SoundLoader,
    mixer: Arc<Mutex<SoundMixer>>,
    /// How loud each kind of sound is when the player has chosen nothing.
    levels: Levels,
    /// How loud the player wants each of them, once it is known.
    mix: Option<SoundMix>,
    clock: SoundClock,
    destination: SoundDestination,
    held: HeldSounds,
    voices: BattleVoices,
    talks: Talks,
    /// Who speaks from when to when, which only depends on the ticks and on the requests.
    register: VoiceRegister,
    lengths: RecordingLengths,
    /// What is known of what is being said, whose ends are only noticed from time to time.
    speeches: Vec<SpeechNote>,
    /// Whether what is ordered belongs to a time that others have already played, which nobody hears.
    is_catching_up: bool,
    /// Ticks in a second.
    tick_rate: u32,
}

impl GameSounds {
    /// Plays on the speakers, or in silence as long as there are none, `seed` deciding what the units say.
    ///
    /// # Errors
    /// Fails when the system refuses the thread that reads the files.
    pub fn play(
        library: Arc<ContentLibrary>,
        levels: Levels,
        tick_rate: u32,
        seed: u64,
    ) -> anyhow::Result<Self> {
        // The speakers change the rate to theirs.
        let mut mixer = SoundMixer::new(RECORDING_RATE, false);
        mixer.set_levels(levels);
        let mixer = Arc::new(Mutex::new(mixer));
        let output = SpeakerOutput::open(Arc::clone(&mixer));
        Self::new(
            library,
            mixer,
            SoundDestination::Speakers(output),
            tick_rate,
            seed,
        )
    }

    /// Writes what would be heard to a WAV file, without playing it, `seed` deciding what the units say.
    ///
    /// # Errors
    /// Fails when the file cannot be created, or when the system refuses the thread that reads the files.
    pub fn record(
        library: Arc<ContentLibrary>,
        path: &Path,
        tick_rate: u32,
        seed: u64,
    ) -> anyhow::Result<Self> {
        let mixer = Arc::new(Mutex::new(SoundMixer::new(RECORDING_RATE, true)));
        let recording = Recording::create(path, RECORDING_RATE)?;
        Self::new(
            library,
            mixer,
            SoundDestination::Recording(recording),
            tick_rate,
            seed,
        )
    }

    /// Goes on without being heard, `seed` deciding what the units say.
    ///
    /// # Errors
    /// Fails when the system refuses the thread that reads the files.
    pub fn unheard(library: Arc<ContentLibrary>, tick_rate: u32, seed: u64) -> anyhow::Result<Self> {
        let mixer = Arc::new(Mutex::new(SoundMixer::new(RECORDING_RATE, false)));
        let destination = SoundDestination::Silence(Silence::default());
        Self::new(library, mixer, destination, tick_rate, seed)
    }

    fn new(
        library: Arc<ContentLibrary>,
        mixer: Arc<Mutex<SoundMixer>>,
        destination: SoundDestination,
        tick_rate: u32,
        seed: u64,
    ) -> anyhow::Result<Self> {
        let levels = mixer.lock().unwrap_or_else(PoisonError::into_inner).levels();
        Ok(Self {
            held: HeldSounds::new(&library),
            voices: BattleVoices::new(&library, Rng::with_seed(seed)),
            talks: Talks::default(),
            register: VoiceRegister::default(),
            lengths: RecordingLengths::new(Arc::clone(&library)),
            speeches: Vec::new(),
            is_catching_up: false,
            loader: SoundLoader::new(Arc::clone(&library)).context("cannot read the sounds")?,
            book: SoundBook::new(library),
            mixer,
            levels,
            mix: None,
            clock: SoundClock::default(),
            destination,
            tick_rate,
        })
    }

    /// Follows the requests of a tick, then lets the time of the tick pass.
    ///
    /// # Errors
    /// Fails when the file cannot be written.
    pub fn advance(
        &mut self,
        requests: impl IntoIterator<Item = SoundRequest>,
        tick_rate: u32,
    ) -> Result<(), RecorderError> {
        self.tick_rate = tick_rate;
        for request in requests {
            match request {
                SoundRequest::Order(order) => self.obey(&order),
                SoundRequest::Unit(request) => self.hear(&request),
                SoundRequest::Speech(request) => self.say(&request),
                SoundRequest::HoldMusic(holds) => self.mixer().hold_music(holds),
                SoundRequest::Film(sound) => {
                    let sound = PendingSound::ready(Box::new(sound));
                    self.mixer().play_music(sound, FULL_VOLUME);
                }
                SoundRequest::MusicFile { file, ticks } => self.play_file(file, ticks),
            }
        }
        for (speaker, clip) in self.talks.advance() {
            if self.say_clip(speaker, clip) {
                self.talks.go_on(speaker);
            }
        }
        for change in self.held.advance() {
            self.change(&change);
        }
        self.register.advance();
        if self.is_catching_up {
            return Ok(());
        }
        let rate = self.mixer().rate();
        let count = self.clock.advance(rate, tick_rate);
        match &mut self.destination {
            SoundDestination::Speakers(speakers) => {
                speakers.advance(count);
                Ok(())
            }
            SoundDestination::Silence(silence) => {
                silence.pass(&self.mixer, count);
                Ok(())
            }
            SoundDestination::Recording(recording) => {
                let mut mixer = self.mixer.lock().unwrap_or_else(PoisonError::into_inner);
                recording.write(&mut mixer, count)
            }
        }
    }

    /// Obeys an order at once.
    pub fn obey(&mut self, order: &SoundOrder) {
        if matches!(order, SoundOrder::Hush | SoundOrder::EndSounds) {
            // What the units still hold starts again.
            self.held.clear();
        }
        match order {
            SoundOrder::EndSounds | SoundOrder::EndVoices(_) => self.talks.clear(),
            SoundOrder::Hush => self.talks.pause(true),
            SoundOrder::Unhush => self.talks.pause(false),
            _ => {}
        }
        if !self.is_obeyed(order) {
            warn!(?order, "nothing in the content is named so");
        }
    }

    /// Makes everything stop and the music wait where it is, or go on, while something else is heard instead of the game.
    ///
    /// What is ordered meanwhile is followed, but no music is heard before the end.
    pub fn rest(&mut self, rests: bool) {
        self.talks.pause(rests);
        if rests {
            self.held.clear();
            self.quieten();
        }
        self.mixer().rest_music(rests, self.length(HUSH_TICKS));
    }

    /// Who speaks and who is about to, for another computer to go on from here.
    pub fn past(&self) -> SoundsPast {
        SoundsPast {
            chance: self.voices.chance(),
            talks: self.talks.clone(),
            register: self.register.clone(),
            speeches: self.speeches.clone(),
        }
    }

    /// Goes on from where another computer was.
    pub fn take_up(&mut self, past: SoundsPast) {
        let SoundsPast {
            chance,
            talks,
            register,
            speeches,
        } = past;
        self.voices.take_chance(chance);
        (self.talks, self.register, self.speeches) = (talks, register, speeches);
    }

    /// Follows what is ordered without anything being heard, or lets everything be heard again.
    pub fn catch_up(&mut self, is_catching_up: bool) {
        self.is_catching_up = is_catching_up;
        // What the units hold starts again once it is heard.
        self.held.clear();
        self.mixer().rest_music(is_catching_up, self.length(HUSH_TICKS));
    }

    /// Ends the voices and the short sounds.
    fn quieten(&mut self) {
        self.register.silence(HUSH_TICKS);
        let length = self.length(HUSH_TICKS);
        let mut mixer = self.mixer();
        mixer.silence_voices(length);
        mixer.end_effects();
    }

    /// Completes the file, if there is one.
    ///
    /// # Errors
    /// Fails when the file cannot be written.
    pub fn finish(self) -> Result<(), RecorderError> {
        match self.destination {
            SoundDestination::Speakers(_) | SoundDestination::Silence(_) => Ok(()),
            SoundDestination::Recording(recording) => recording.finish(),
        }
    }

    /// Plays another music at once.
    pub fn play_music(&mut self, music: SoundRequest) {
        match music {
            SoundRequest::MusicFile { file, ticks } => self.play_file(file, ticks),
            SoundRequest::Order(order) => self.obey(&order),
            _ => {}
        }
    }

    /// Plays a file of the player as the music, again and again.
    fn play_file(&self, file: PathBuf, ticks: Option<i64>) {
        let sound = self.loader.player_music(file);
        match ticks {
            None => self.mixer().play_music(sound, FULL_VOLUME),
            Some(ticks) => {
                let length = self.length(u32::try_from(ticks).unwrap_or_default());
                self.mixer().change_music(sound, FULL_VOLUME, length);
            }
        }
    }

    /// Obeys an order, unless what it names does not exist.
    fn is_obeyed(&mut self, order: &SoundOrder) -> bool {
        match order {
            SoundOrder::Effect(name) => {
                let interface = EffectOrigin {
                    owner: INTERFACE,
                    ..EffectOrigin::default()
                };
                return self.play_effect(name, interface);
            }
            SoundOrder::Music(name) => {
                let Some(music) = self.book.music(name) else {
                    return false;
                };
                let sound = self.loader.recording(&music.file, music.repeats);
                self.mixer().play_music(sound, music.volume);
            }
            SoundOrder::ChangeMusic { music, ticks } => {
                let Some(music) = self.book.music(music) else {
                    return false;
                };
                let sound = self.loader.recording(&music.file, music.repeats);
                let length = self.length(u32::try_from(*ticks).unwrap_or_default());
                self.mixer().change_music(sound, music.volume, length);
            }
            SoundOrder::Jingle(name) => {
                let Some(jingle) = self.book.jingle(name) else {
                    return false;
                };
                let sound = self.loader.recording(&jingle.file, jingle.repeats);
                let ticks = match jingle.repeats {
                    Some(_) => None,
                    None => self.lengths.ticks(&jingle.file, self.tick_rate),
                };
                let voice = self.register.speak(VoiceOrder {
                    speaker: None,
                    priority: ORDERED_PRIORITY,
                    ticks,
                });
                self.pronounce(Speech {
                    channel: voice.channel,
                    sound,
                    volume: jingle.volume,
                });
            }
            SoundOrder::Voice {
                speaker,
                clip,
                shows_face,
            } => {
                let Some(clip) = self.book.clip(speaker, clip) else {
                    return false;
                };
                let number = self.speak(&clip, ORDERED_PRIORITY);
                let note = clip.note(number, None, *shows_face);
                self.remember(note);
            }
            // Only the units of a battle, which are not there, have occasions to speak.
            SoundOrder::Speech { .. } => return false,
            SoundOrder::Silence(ticks) => {
                let ticks = u32::try_from(*ticks).unwrap_or_default();
                self.mixer().fade_music(MusicFade {
                    share: 0.0,
                    length: self.length(ticks),
                    ends: true,
                });
            }
            SoundOrder::EndSounds => self.mixer().end_effects(),
            SoundOrder::EndVoices(ticks) => {
                let ticks = u32::try_from(*ticks).unwrap_or_default();
                let length = self.length(ticks);
                self.register.silence(ticks);
                self.mixer().silence_voices(length);
            }
            SoundOrder::Hush => {
                self.quieten();
                self.mixer().fade_music(MusicFade {
                    share: HUSHED_SHARE,
                    length: self.length(HUSH_TICKS),
                    ends: false,
                });
            }
            SoundOrder::Unhush => self.mixer().fade_music(MusicFade {
                share: 1.0,
                length: self.length(HUSH_TICKS),
                ends: false,
            }),
            SoundOrder::Mix(mix) => {
                self.mix = Some(*mix);
                self.follow(*mix);
            }
        }
        true
    }

    /// How loud the player wants each kind of sound, once it is known.
    pub const fn mix(&self) -> Option<SoundMix> {
        self.mix
    }

    /// Changes how loud everything is.
    fn follow(&self, mix: SoundMix) {
        let mut mixer = self.mixer();
        mixer.set_levels(Levels {
            master: self.levels.master,
            music: self.levels.music * mix.music,
            voices: self.levels.voices * mix.voices,
            effects: self.levels.effects * mix.effects,
        });
        mixer.set_mono(mix.is_mono);
    }

    /// Plays what a unit is heard doing.
    fn hear(&mut self, request: &UnitRequest) {
        let owner = request.unit.map_or(INTERFACE, |unit| FIRST_UNIT + unit);
        let place = |is_near| {
            if is_near {
                request.near_place
            } else {
                request.place
            }
        };
        match &request.sound {
            UnitSound::Played { sound, is_near } => self.change(&HeldChange {
                owner,
                place: place(*is_near),
                sound: sound.clone(),
            }),
            UnitSound::Held(name) => {
                let Some(is_near) = self.held_is_near(name) else {
                    return;
                };
                for change in self.held.hold(owner, name, place(is_near), self.tick_rate) {
                    self.change(&change);
                }
            }
            UnitSound::Restarted(name) => {
                let Some(is_near) = self.held_is_near(name) else {
                    return;
                };
                if let Some(change) = self.held.restart(owner, name, place(is_near)) {
                    self.change(&change);
                }
            }
            UnitSound::Said(occasion) => {
                if let Some(unit) = request.unit {
                    self.say(&SpeechRequest {
                        unit,
                        speaker: request.speaker,
                        occasion: occasion.to_string(),
                        variant: None,
                    });
                }
            }
            UnitSound::Words(words) => self.say_words(words),
        }
    }

    /// Whether a sound that goes on is heard from close by, if its name is known.
    fn held_is_near(&self, name: &str) -> Option<bool> {
        let held = self.held.find(name);
        if held.is_none() {
            warn!(%name, "no sound that goes on has this name");
        }
        held.map(|held| held.is_near)
    }

    /// Makes a unit speak, unless something more important is being said.
    fn say(&mut self, request: &SpeechRequest) {
        let Some(line) = self.voices.choose(request) else {
            return;
        };
        let speaker = SoundName::Number(line.speaker);
        let Some(clip) = self.book.clip(&speaker, &SoundName::Named(line.clip)) else {
            return;
        };
        if self.register.can_speak(Some(clip.position), line.priority) {
            let number = self.speak(&clip, line.priority);
            let note = clip.note(number, Some(request.unit), line.shows_face);
            self.remember(note);
        }
    }

    /// Makes a voice say one of its clips, or starts its talk.
    fn say_words(&mut self, words: &UnitWords) {
        if words.is_talk {
            self.talks.start(words);
        } else if !self.talks.keep(words.speaker)
            && let Some(clip) = self.voices.pick(&words.clips)
        {
            self.say_clip(words.speaker, clip);
        }
    }

    /// Says a clip, unless its speaker says something else, and tells whether it has started.
    fn say_clip(&mut self, speaker: i64, clip: i64) -> bool {
        let (speaker, name) = (SoundName::Number(speaker), SoundName::Number(clip));
        let Some(clip) = self.book.clip(&speaker, &name) else {
            warn!(%speaker, clip = %name, "nobody says this");
            return true;
        };
        let can_speak = self.register.can_speak(Some(clip.position), WORDS_PRIORITY);
        if can_speak {
            let number = self.speak(&clip, WORDS_PRIORITY);
            let note = clip.note(number, None, false);
            self.remember(note);
        }
        can_speak
    }

    /// Plays a clip, and gives the number of the speech.
    fn speak(&mut self, clip: &BookClip, priority: u32) -> u64 {
        trace!(tick = self.clock.ticks(), clip = %clip.clip.file, priority, "a voice starts");
        let sound = self.loader.recording(&clip.clip.file, None);
        let ticks = match clip.clip.length {
            Some(length) => Some(length_in_ticks(
                Duration::from_millis(length.into()),
                self.tick_rate,
            )),
            None => self.lengths.ticks(&clip.clip.file, self.tick_rate),
        };
        let voice = self.register.speak(VoiceOrder {
            speaker: Some(clip.position),
            priority,
            ticks,
        });
        self.pronounce(Speech {
            channel: voice.channel,
            sound,
            volume: clip.clip.volume,
        });
        voice.number
    }

    /// Lets something that is said be heard.
    fn pronounce(&self, speech: Speech) {
        if !self.is_catching_up {
            self.mixer().speak(speech);
        }
    }

    /// Keeps what is known of a speech, and forgets those that are over.
    fn remember(&mut self, note: SpeechNote) {
        let spoken: Vec<_> = self.register.spoken().map(|voice| voice.number).collect();
        self.speeches.retain(|speech| spoken.contains(&speech.number));
        self.speeches.push(note);
    }

    /// What is being said, the same requests always giving the same voices at the same ticks.
    pub fn voices(&self) -> Vec<HeardVoice> {
        let voices = self.register.spoken().filter_map(|voice| {
            let mut notes = self.speeches.iter();
            let note = notes.find(|note| note.number == voice.number)?;
            Some(note.at(voice.channel, self.length(voice.played)))
        });
        voices.collect()
    }

    /// Plays a short sound of a unit.
    fn change(&self, change: &HeldChange) {
        let origin = EffectOrigin {
            owner: change.owner,
            volume: change.place.volume,
            pan: change.place.pan,
        };
        if !self.play_effect(&change.sound, origin) {
            debug!(sound = %change.sound, "no sound of a unit has this name");
        }
    }

    fn play_effect(&self, name: &SoundName, origin: EffectOrigin) -> bool {
        let Some((position, sound)) = self.book.sound(name) else {
            return false;
        };
        if self.is_catching_up {
            return true;
        }
        trace!(
            tick = self.clock.ticks(),
            sound = %name,
            owner = origin.owner,
            volume = origin.volume,
            pan = origin.pan,
            "a sound starts"
        );
        let layers = self.layers(sound);
        let mut mixer = self.mixer();
        for ended in sound.ends.iter().filter_map(|id| self.book.sound_position(id)) {
            mixer.end_effect(ended, origin.owner);
        }
        mixer.play_effect(Effect {
            sound: position,
            origin,
            layers,
        });
        true
    }

    fn layers(&self, sound: &SoundDefinition) -> Vec<EffectLayer> {
        let layers = sound.layers.iter();
        layers
            .map(|layer| EffectLayer {
                sound: self.loader.layer(layer),
                volume: layer.volume,
                pan: layer.pan,
                release: Duration::try_from_secs_f64(layer.release).unwrap_or_default(),
                channel: layer.channel,
                is_exclusive: layer.is_exclusive,
                priority: layer.priority,
            })
            .collect()
    }

    fn mixer(&self) -> MutexGuard<'_, SoundMixer> {
        self.mixer.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn length(&self, ticks: u32) -> Duration {
        Duration::from_secs(ticks.into()) / self.tick_rate.max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tested_discs::{discs, library};

    const TICK_RATE: u32 = 60;
    /// Frames of two seconds, in which a music is heard and has time to fade.
    const FRAMES: usize = 2 * RECORDING_RATE as usize;

    /// The loudest of the next two seconds.
    fn loudness(mixer: &Mutex<SoundMixer>) -> f32 {
        let mut frames = vec![[0.0; 2]; FRAMES];
        mixer.lock().expect("a mixer").render(&mut frames);
        let samples = frames.as_flattened().iter();
        samples.fold(0.0, |loudest, sample| loudest.max(sample.abs()))
    }

    #[test]
    fn no_music_is_heard_while_the_game_rests() {
        for disc in discs() {
            let library = Arc::new(library(&disc).expect("the content"));
            let mut musics = library
                .musics
                .keys()
                .map(|name| SoundName::Named(name.to_string()));
            let mut next = || SoundOrder::Music(musics.next().expect("a music"));
            let mixer = Arc::new(Mutex::new(SoundMixer::new(RECORDING_RATE, true)));
            let nowhere = SoundDestination::Silence(Silence::default());
            let mut sounds = GameSounds::new(Arc::clone(&library), Arc::clone(&mixer), nowhere, TICK_RATE, 1)
                .expect("the sounds");
            sounds.obey(&next());
            assert!(loudness(&mixer) > 0.0);
            sounds.rest(true);
            loudness(&mixer);
            assert_eq!(loudness(&mixer), 0.0);
            for order in [SoundOrder::Unhush, next()] {
                sounds.obey(&order);
                assert_eq!(loudness(&mixer), 0.0, "{order:?}");
            }
            sounds.rest(false);
            assert!(loudness(&mixer) > 0.0);
        }
    }

    #[test]
    fn whoever_comes_late_hears_nothing_until_then_and_knows_who_speaks() {
        for disc in discs() {
            let library = Arc::new(library(&disc).expect("the content"));
            let (speaker, voice) = library.voices.iter().next().expect("a voice");
            let clips = voice.clips.keys().take(2);
            let words = clips.map(|clip| SoundOrder::Voice {
                speaker: SoundName::Named(speaker.to_string()),
                clip: SoundName::Named(clip.clone()),
                shows_face: false,
            });
            let words: Vec<_> = words.collect();
            let mixer = Arc::new(Mutex::new(SoundMixer::new(RECORDING_RATE, true)));
            let new = |mixer: &Arc<Mutex<SoundMixer>>, seed| {
                let nowhere = SoundDestination::Silence(Silence::default());
                GameSounds::new(Arc::clone(&library), Arc::clone(mixer), nowhere, TICK_RATE, seed)
                    .expect("the sounds")
            };
            let mut first = new(&Arc::new(Mutex::new(SoundMixer::new(RECORDING_RATE, false))), 1);
            first.obey(&words[0]);
            first.advance([], TICK_RATE).expect("nothing to write");
            let mut late = new(&mixer, 2);
            let past = serde_json::to_string(&first.past()).expect("a past");
            late.take_up(serde_json::from_str(&past).expect("a past"));
            assert_eq!(late.past(), first.past());
            late.catch_up(true);
            for sounds in [&mut first, &mut late] {
                let said = [words[1].clone().into()];
                sounds.advance(said, TICK_RATE).expect("nothing to write");
            }
            assert!(!first.voices().is_empty());
            assert_eq!(late.voices(), first.voices());
            assert_eq!(late.past(), first.past());
            assert_eq!(loudness(&mixer), 0.0);
            late.catch_up(false);
            late.obey(&words[0]);
            assert!(loudness(&mixer) > 0.0);
        }
    }
}
