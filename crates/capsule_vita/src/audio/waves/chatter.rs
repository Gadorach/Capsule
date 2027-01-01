//! Unscripted remarks have a much larger pool than the known mission
//! lines. Choose on the simulation clock, but only read on the loader.
use super::*;
use capsule_audio::voices::SpokenVoice;
use capsule_content::definition::audio::VoiceRules;
use capsule_simulation::sound::{
    BattleSpeakers, BattleVoices, ChosenLine, SpeechRequest, Talks, WORDS_PRIORITY,
};
use std::{collections::VecDeque, sync::mpsc, thread};

struct Request {
    speaker: i64,
    key: String,
    reply: mpsc::Sender<Clip>,
}
struct Pending {
    voice: SpokenVoice,
    talk: Option<i64>,
    unit: Option<(UnitId, Option<DefinitionId>)>,
    recording: mpsc::Receiver<Clip>,
}

fn load(lib: &ContentLibrary, requests: mpsc::Receiver<Request>) {
    // Keep recent recordings within a fixed byte budget. Oversized clips
    // play directly without displacing frequently repeated lines.
    const BUDGET: usize = 512 * 1024;
    let mut cache: VecDeque<(i64, String, Clip)> = VecDeque::new();
    let mut bytes = 0;
    for request in requests {
        let Request { speaker, key, reply } = request;
        let hit = cache.iter().position(|(n, k, _)| *n == speaker && *k == key);
        let clip = if let Some(index) = hit {
            let (_, _, clip) = cache.remove(index).unwrap();
            bytes -= clip.bytes.len();
            clip
        } else if let Some(clip) = Clip::recording(lib, speaker, &key) {
            clip
        } else {
            checkpoint!("Missing combat clip {speaker}:{key}");
            continue;
        };
        let _ = reply.send(clip.clone());
        if clip.bytes.len() <= BUDGET {
            bytes += clip.bytes.len();
            while bytes > BUDGET || cache.len() >= 12 {
                let (_, _, old) = cache.pop_back().unwrap();
                bytes -= old.bytes.len();
            }
            cache.push_front((speaker, key, clip));
        }
    }
}

pub(super) struct Chatter {
    voices: BattleVoices,
    speakers: BattleSpeakers,
    talks: Talks,
    load: mpsc::SyncSender<Request>,
    pending: [Option<Pending>; 2],
}
impl Chatter {
    pub(super) fn new<'scope, 'env>(
        scope: &'scope thread::Scope<'scope, 'env>,
        lib: &'env ContentLibrary,
        rules: VoiceRules,
        leaders: bool,
        seed: u64,
    ) -> Option<Self> {
        let (sender, receiver) = mpsc::sync_channel(4);
        if let Err(error) = thread::Builder::new()
            .stack_size(1024 * 1024)
            .spawn_scoped(scope, move || load(lib, receiver))
        {
            checkpoint!("Combat voice loader unavailable: {error}");
            return None;
        }
        Some(Self {
            speakers: BattleSpeakers::new(lib, rules, leaders),
            voices: BattleVoices::new(lib, fastrand::Rng::with_seed(seed)),
            talks: Talks::default(),
            load: sender,
            pending: [None, None],
        })
    }
    pub(super) fn clear(&mut self, keep_talks: bool) {
        if !keep_talks {
            self.talks.clear();
        }
        self.pending = [None, None];
    }
    fn ask(
        &mut self,
        register: &mut VoiceRegister,
        line: ChosenLine,
        unit: Option<(UnitId, Option<DefinitionId>)>,
        talk: bool,
    ) -> bool {
        let speaker = Some(line.speaker as usize);
        if !register.can_speak(speaker, line.priority) {
            return false;
        }
        let (reply, recording) = mpsc::channel();
        if self
            .load
            .try_send(Request {
                speaker: line.speaker,
                key: line.clip,
                reply,
            })
            .is_err()
        {
            return false;
        }
        // Expire stalled reads. A higher priority voice may replace this
        // reservation immediately, including a scripted wave on the next tick.
        let voice = register.speak(VoiceOrder {
            speaker,
            priority: line.priority,
            ticks: Some(120),
        });
        self.pending[voice.channel] = Some(Pending {
            voice,
            talk: talk.then_some(line.speaker),
            unit,
            recording,
        });
        true
    }
    fn words(&mut self, register: &mut VoiceRegister, speaker: i64, key: i64, talk: bool) -> bool {
        self.ask(
            register,
            ChosenLine {
                speaker,
                clip: key.to_string(),
                priority: WORDS_PRIORITY,
                shows_face: false,
            },
            None,
            talk,
        )
    }
    pub(super) fn receive(
        &mut self,
        battle: &Battle,
        register: &mut VoiceRegister,
        active: &mut [Option<Active>; 2],
        audio: &mut Audio<'_>,
    ) {
        for (channel, slot) in self.pending.iter_mut().enumerate() {
            let Some(pending) = slot.as_ref() else { continue };
            if !register
                .spoken()
                .any(|voice| voice.number == pending.voice.number)
            {
                *slot = None;
                continue;
            }
            let result = pending.recording.try_recv();
            if matches!(result, Err(mpsc::TryRecvError::Empty)) {
                continue;
            }
            let pending = slot.take().unwrap();
            // A pause or script can cancel an outstanding request. Keep the
            // sentence queued until it actually starts or proves unreadable.
            if let Some(speaker) = pending.talk {
                self.talks.go_on(speaker);
            }
            let Ok(clip) = result else {
                register.loaded(pending.voice, 0);
                continue;
            };
            if !register.loaded(pending.voice, clip.ticks) {
                continue;
            }
            let Ok(sound) = AdxStream::open(clip.bytes.clone(), None) else {
                continue;
            };
            active[channel] = pending.unit.and_then(|(id, leader)| {
                let unit = battle.unit(id)?;
                (unit.spawn().commander == leader).then(|| Active::new(id, leader, &clip))
            });
            audio.send(Cue::Voice(Speech {
                channel,
                sound: PendingSound::ready(Box::new(sound)),
                volume: clip.volume,
            }));
            #[cfg(all(feature = "preview", not(target_os = "vita")))]
            if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("chatter") {
                checkpoint!(
                    "Combat voice: speaker={} channel={channel} ticks={} portrait={}",
                    clip.speaker,
                    clip.ticks,
                    active[channel].is_some()
                );
            }
        }
    }
    pub(super) fn units(&mut self, battle: &Battle, register: &mut VoiceRegister) {
        for event in battle.sounds() {
            match &event.sound {
                UnitSound::Said(occasion) => {
                    let Some(id) = event.unit else { continue };
                    let Some(unit) = battle.unit(id) else { continue };
                    let request = SpeechRequest {
                        unit: id.index(),
                        speaker: self.speakers.of(unit),
                        occasion: occasion.to_string(),
                        variant: None,
                    };
                    if let Some(line) = self.voices.choose(&request) {
                        let source = line.shows_face.then(|| (id, unit.spawn().commander.clone()));
                        self.ask(register, line, source, false);
                    }
                }
                UnitSound::Words(_) if !self.speakers.hear(&event.sound) => (),
                UnitSound::Words(words) if words.is_talk => self.talks.start(words),
                UnitSound::Words(words) if !self.talks.keep(words.speaker) => {
                    if let Some(clip) = self.voices.pick(&words.clips) {
                        self.words(register, words.speaker, clip, false);
                    }
                }
                _ => (),
            }
        }
    }
    pub(super) fn converse(&mut self, register: &mut VoiceRegister) {
        for (speaker, clip) in self.talks.advance() {
            self.words(register, speaker, clip, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use capsule_simulation::unit::UnitWords;
    use std::time::Instant;

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn conversations_wait_for_playback_and_survive_pause_but_not_lessons() -> anyhow::Result<()> {
        let game = super::super::tests::game()?;
        let lib = &game.library;
        let scene = game.start(game.defaults(), 17)?;
        let battle = &scene.battle;
        let rules = battle.rules().definition().sounds.voices;
        let audio = Audio::new(lib, None);
        let (audio, ()) = audio.during_battle(lib, rules, true, 17, |audio| {
            let mut waves = audio.waves.take().unwrap();
            let chatter = waves.chatter.as_mut().unwrap();
            let register = &mut waves.register;
            chatter.talks.start(&UnitWords {
                speaker: 18,
                clips: vec![19, 20],
                delay_ticks: 0,
                is_talk: true,
            });
            chatter.converse(register);
            assert!(!chatter.words(register, 18, 21, false));
            let script = register.speak(VoiceOrder {
                speaker: Some(18),
                priority: 255,
                ticks: Some(1),
            });
            chatter.receive(battle, register, &mut waves.active, audio);
            assert_eq!(register.spoken().next(), Some(script));
            assert!(chatter.pending.iter().all(Option::is_none));
            register.advance();
            chatter.converse(register);
            assert!(chatter.pending[0].is_some());
            audio.waves = Some(waves);
            audio.hush(true);
            audio.hush(false);
            let mut waves = audio.waves.take().unwrap();
            let chatter = waves.chatter.as_mut().unwrap();
            assert!(chatter.pending.iter().all(Option::is_none));
            assert_eq!(chatter.talks.advance(), [(18, 19)]);
            let register = &mut waves.register;
            chatter.converse(register);
            let deadline = Instant::now() + Duration::from_secs(5);
            while chatter.pending[0].is_some() {
                chatter.receive(battle, register, &mut waves.active, audio);
                assert!(Instant::now() < deadline, "Voice loader timed out");
                thread::yield_now();
            }
            assert_eq!(chatter.talks.advance(), [(18, 20)]);
            chatter.converse(register);
            assert!(chatter.pending[0].is_none());
            let mut audible = false;
            let mut frames = [[0.; 2]; 800];
            for _ in 0..900 {
                audio.render_samples(&mut frames);
                audible |= frames.as_flattened().iter().any(|s| s.abs() > 0.001);
                register.advance();
                if register.spoken().next().is_none() {
                    break;
                }
            }
            assert!(audible);
            chatter.converse(register);
            assert!(chatter.pending[0].is_some());
            audio.waves = Some(waves);
            audio.stop_speaking(false);
            let waves = audio.waves.as_ref().unwrap();
            assert!(!waves.chatter.as_ref().unwrap().talks.keep(18));
            assert!(waves.register.spoken().next().is_none());
        });
        // Cancel a subsequent battle with an outstanding disc read.
        let (audio, ()) = audio.during_battle(lib, rules, true, 19, |audio| {
            let waves = audio.waves.as_mut().unwrap();
            assert!(
                waves
                    .chatter
                    .as_mut()
                    .unwrap()
                    .words(&mut waves.register, 18, 21, false)
            );
        });
        assert!(audio.waves.is_none());
        Ok(())
    }
}
