//! Screen-visible speech follows the game clock. In particular it cannot
//! depend on when the audio worker finishes a disc read.
use anyhow::{Context, Result};
use capsule_audio::{
    stream::recording_length,
    voices::{VOICE_COUNT, VoiceOrder, VoiceRegister},
};
use capsule_content::{
    asset::AssetName,
    definition::audio::SoundName,
    library::{ContentLibrary, VoiceLengths},
};
use capsule_screen::board::SoundOrder;
use capsule_session::SoundsPast;
use capsule_simulation::{
    battle::Battle,
    sound::{BattleSpeakers, BattleVoices, HeardVoice, SpeechNote, SpeechRequest, Talks, WORDS_PRIORITY},
    unit::{UnitId, UnitSound},
};
use std::{collections::HashMap, sync::Arc, time::Duration};

#[cfg(any(vita_debugger, feature = "preview"))]
#[derive(Debug, PartialEq)]
pub(crate) enum Playback {
    Clip {
        file: AssetName,
        volume: f32,
        channel: usize,
    },
    Order(SoundOrder),
}

pub(super) struct Timeline {
    lib: Arc<ContentLibrary>,
    lengths: HashMap<AssetName, u32>,
    pub(super) agreed: VoiceLengths,
    speakers: BattleSpeakers,
    choices: BattleVoices,
    talks: Talks,
    register: VoiceRegister,
    notes: [Option<SpeechNote>; VOICE_COUNT],
    #[cfg(any(vita_debugger, feature = "preview"))]
    pub playback: Vec<Playback>,
}

impl Timeline {
    pub fn new(lib: &Arc<ContentLibrary>, battle: &Battle, agreed: VoiceLengths, past: SoundsPast) -> Self {
        let SoundsPast {
            chance,
            talks,
            register,
            mut speeches,
        } = past;
        // Desktop stores the active notes in request order. A newer clip
        // can have replaced an older one in either channel.
        let mut notes = [const { None }; VOICE_COUNT];
        for voice in register.spoken() {
            if let Some(index) = speeches.iter().position(|note| note.number == voice.number) {
                notes[voice.channel] = Some(speeches.swap_remove(index));
            }
        }
        Self {
            lib: lib.clone(),
            lengths: HashMap::new(),
            agreed,
            speakers: BattleSpeakers::new(lib, battle.rules().definition().sounds.voices, false),
            choices: BattleVoices::new(lib, fastrand::Rng::with_seed(chance)),
            talks,
            register,
            notes,
            #[cfg(any(vita_debugger, feature = "preview"))]
            playback: Vec::new(),
        }
    }

    // The desktop retries a queued conversation if a channel is busy.
    // Missing clips are skipped so the rest of the conversation can run.
    fn line(
        &mut self,
        speaker: i64,
        key: &str,
        priority: u32,
        unit: Option<usize>,
        shows_face: bool,
    ) -> Result<bool> {
        let Some((position, (id, voice))) = self
            .lib
            .voices
            .iter()
            .enumerate()
            .find(|(_, (_, v))| v.number == Some(speaker))
        else {
            return Ok(true);
        };
        let Some(clip) = voice.clips.get(key) else {
            return Ok(true);
        };
        if (unit.is_some() || priority < 255) && !self.register.can_speak(Some(position), priority) {
            return Ok(false);
        }
        let ms = if let Some(ms) = self.agreed.milliseconds(id, key).or(clip.length) {
            u32::from(ms)
        } else if let Some(&ms) = self.lengths.get(&clip.file) {
            ms
        } else {
            // Local diagnostics have no peer to extend the recording.
            let time = recording_length(self.lib.assets.open(&clip.file)?)?.context("Repeating voice")?;
            let ms = time.as_millis().min(u128::from(u16::MAX)) as u32;
            self.lengths.insert(clip.file.clone(), ms);
            ms
        };
        let ticks = (Duration::from_millis(ms.into()).as_secs_f64() * 60.).ceil() as u32;
        let voice = self.register.speak(VoiceOrder {
            speaker: Some(position),
            priority,
            ticks: Some(ticks),
        });
        self.notes[voice.channel] = Some(SpeechNote {
            number: voice.number,
            speaker: SoundName::Number(speaker),
            unit,
            shows_face,
            mouth: clip.mouth.clone(),
        });
        #[cfg(any(vita_debugger, feature = "preview"))]
        self.playback.push(Playback::Clip {
            file: clip.file.clone(),
            volume: clip.volume,
            channel: voice.channel,
        });
        Ok(true)
    }

    fn say(&mut self, battle: &Battle, id: UnitId, occasion: String, variant: Option<usize>) -> Result<()> {
        let Some(unit) = battle.unit(id) else {
            return Ok(());
        };
        let request = SpeechRequest {
            unit: id.index(),
            speaker: self.speakers.of(unit),
            occasion,
            variant,
        };
        if let Some(line) = self.choices.choose(&request) {
            self.line(
                line.speaker,
                &line.clip,
                line.priority,
                Some(id.index()),
                line.shows_face,
            )?;
        }
        Ok(())
    }

    pub fn advance(
        &mut self,
        battle: &Battle,
        hears: bool,
        orders: Vec<SoundOrder>,
    ) -> Result<Vec<HeardVoice>> {
        #[cfg(any(vita_debugger, feature = "preview"))]
        self.playback.clear();
        if hears {
            for event in battle.sounds() {
                if !self.speakers.hear(&event.sound) {
                    continue;
                }
                match &event.sound {
                    UnitSound::Said(occasion) => {
                        if let Some(id) = event.unit {
                            self.say(battle, id, occasion.to_string(), None)?;
                        }
                    }
                    UnitSound::Words(words) => {
                        if words.is_talk {
                            self.talks.start(words);
                        } else if !self.talks.keep(words.speaker)
                            && let Some(key) = self.choices.pick(&words.clips)
                        {
                            self.line(words.speaker, &key.to_string(), WORDS_PRIORITY, None, false)?;
                        }
                    }
                    _ => (),
                }
            }
        }
        for order in orders {
            #[cfg(any(vita_debugger, feature = "preview"))]
            if !matches!(order, SoundOrder::Voice { .. } | SoundOrder::Speech { .. }) {
                self.playback.push(Playback::Order(order.clone()));
            }
            match order {
                SoundOrder::Hush => {
                    self.talks.pause(true);
                    self.register.silence(30);
                }
                SoundOrder::Unhush => self.talks.pause(false),
                SoundOrder::EndSounds => self.talks.clear(),
                SoundOrder::EndVoices(ticks) => {
                    self.talks.clear();
                    self.register.silence(ticks.try_into().unwrap_or_default());
                }
                SoundOrder::Speech {
                    unit,
                    occasion,
                    variant,
                } => {
                    let id = UnitId::new(unit);
                    if battle.outcome().is_none() && battle.unit(id).is_some() && !battle.is_silent(id) {
                        self.say(battle, id, occasion, variant)?;
                    }
                }
                SoundOrder::Voice {
                    speaker: SoundName::Number(speaker),
                    clip,
                    shows_face,
                } => {
                    self.line(speaker, &clip.to_string(), 255, None, shows_face)?;
                }
                _ => (),
            }
        }
        for (speaker, key) in self.talks.advance() {
            if self.line(speaker, &key.to_string(), WORDS_PRIORITY, None, false)? {
                self.talks.go_on(speaker);
            }
        }
        self.register.advance();
        Ok(self
            .register
            .spoken()
            .filter_map(|voice| {
                let note = self.notes[voice.channel]
                    .as_ref()
                    .filter(|n| n.number == voice.number)?;
                Some(note.at(
                    voice.channel,
                    Duration::from_secs_f64(f64::from(voice.played) / 60.),
                ))
            })
            .collect())
    }
}
