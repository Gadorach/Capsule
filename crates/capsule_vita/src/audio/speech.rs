//! The menu orders a clip by speaker and number. Use Capsule's voice
//! register to replace a speaker's previous line. Only the loader reads
//! the archive; the audio worker mixes other sources while it waits.
use super::*;
use capsule_audio::{
    mixer::Speech,
    stream::SoundStream,
    voices::{VoiceOrder, VoiceRegister},
};
use std::{sync::mpsc, thread};

struct Request {
    file: AssetName,
    ready: mpsc::Sender<Box<dyn SoundStream>>,
}
pub(super) struct Voices {
    load: mpsc::SyncSender<Request>,
    register: VoiceRegister,
}
impl Voices {
    pub(super) fn request(&self, file: &AssetName) -> Option<PendingSound> {
        let (ready, sound) = PendingSound::new();
        self.load
            .try_send(Request {
                file: file.clone(),
                ready,
            })
            .ok()?;
        Some(sound)
    }
}
fn stream(lib: &ContentLibrary, file: AssetName) -> anyhow::Result<AdxStream> {
    let bytes = lib.assets.read(&AssetReference::whole(file))?;
    Ok(AdxStream::open(bytes.into(), None)?)
}
impl Audio<'_> {
    // The battle lesson must not read the disc on a simulation tick.
    pub(crate) fn lesson_clip(lib: &ContentLibrary, speaker: i64, number: i64) -> Option<Cue> {
        let voice = lib.voices.values().find(|voice| voice.number == Some(speaker))?;
        let line = voice.clips.get(&number.to_string())?;
        let recording = stream(lib, line.file.clone()).ok()?;
        Some(Cue::Voice(Speech {
            channel: 0,
            sound: PendingSound::ready(Box::new(recording)),
            volume: line.volume,
        }))
    }
    pub fn enable_voices<'scope, 'env>(
        &mut self,
        scope: &'scope thread::Scope<'scope, 'env>,
        lib: &'env ContentLibrary,
    ) {
        let (load, requests) = mpsc::sync_channel::<Request>(2);
        let worker = thread::Builder::new()
            .stack_size(1024 * 1024)
            .spawn_scoped(scope, move || {
                while let Ok(request) = requests.recv() {
                    match stream(lib, request.file) {
                        Ok(clip) => {
                            let _ = request.ready.send(Box::new(clip));
                        }
                        Err(e) => checkpoint!("Voice unavailable: {e:#}"),
                    }
                }
            });
        match worker {
            Ok(_) => {
                self.voices = Some(Voices {
                    load,
                    register: Default::default(),
                })
            }
            Err(e) => checkpoint!("Voice loader disabled: {e}"),
        }
    }
    pub fn voice(&mut self, lib: &ContentLibrary, speaker: i64, clip: i64) -> bool {
        let Some(voices) = self.voices.as_mut() else {
            return false;
        };
        let Some(line) = lib
            .voices
            .values()
            .find(|v| v.number == Some(speaker))
            .and_then(|v| v.clips.get(&clip.to_string()))
        else {
            return false;
        };
        let Some(sound) = voices.request(&line.file) else {
            return false;
        };
        // A finished track is already silent. Only channel ownership
        // matters here, since scripted lines always have top priority.
        let next = voices.register.speak(VoiceOrder {
            speaker: Some(speaker as usize),
            priority: 255,
            ticks: None,
        });
        self.send(Cue::Voice(Speech {
            channel: next.channel,
            sound,
            volume: line.volume,
        }));
        true
    }
    pub fn jingle(&mut self, lib: &ContentLibrary, number: i64) {
        let Some(record) = lib.jingles.values().find(|j| j.number == Some(number)) else {
            return;
        };
        if let Some(sound) = self.voices.as_ref().and_then(|v| v.request(&record.file)) {
            self.send(Cue::Voice(Speech {
                channel: 1,
                sound,
                volume: record.volume,
            }));
        }
    }
    pub fn end_voices(&mut self, ticks: u32) {
        if let Some(voices) = self.voices.as_mut() {
            voices.register = VoiceRegister::default();
            self.send(Cue::Silence(Duration::from_secs_f64(f64::from(ticks) / 60.)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::{Context, Result};
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn story_clips_are_addressable_and_play_through_the_mixer() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let (lib, _) = crate::cache::load(
            crate::paths(disc.into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../content")),
            std::path::Path::new(&cache),
        )?;
        let scenes = lib
            .missions
            .values()
            .flat_map(|m| [&m.before, &m.after_win, &m.after_loss, &m.dialogue])
            .chain(lib.events.values().map(|e| &e.steps));
        let mut recordings = std::collections::BTreeSet::new();
        for step in scenes.flatten().filter(|s| s.act == "voice") {
            let speaker = crate::campaign::number(&step.values, "speaker");
            let clip = crate::campaign::number(&step.values, "clip");
            let file = &lib
                .voices
                .values()
                .find(|v| v.number == Some(speaker))
                .context("speaker")?
                .clips
                .get(&clip.to_string())
                .with_context(|| format!("speaker {speaker}, clip {clip}"))?
                .file;
            assert!(lib.assets.contains(file));
            recordings.insert(file.clone());
        }
        assert!(recordings.len() > 100);
        recordings.extend(lib.jingles.values().map(|j| j.file.clone()));
        for file in recordings {
            let header = *stream(&lib, file)?.header();
            assert!(header.frame_count > 0 && header.repeat.is_none());
        }
        thread::scope(|scope| {
            let mut audio = Audio::new(&lib, None);
            audio.mixer = SoundMixer::new(48000, true);
            audio.enable_voices(scope, &lib);
            assert!(audio.voice(&lib, 0, 134));
            let mut frames = vec![[0.; 2]; 48000];
            audio.mixer.render(&mut frames);
            assert!(frames.iter().flatten().any(|v| v.abs() > 0.001));
            audio.end_voices(1);
            audio.mixer.render(&mut frames);
            assert!(frames[1024..].iter().flatten().all(|v| *v == 0.));
            assert!(audio.voice(&lib, 14, 74));
            audio.mixer.render(&mut frames);
            assert!(frames.iter().flatten().any(|v| v.abs() > 0.001));
        });
        Ok(())
    }
}
