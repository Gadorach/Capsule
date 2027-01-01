//! Read the banks and prepare the mixer during loading. Only start playback
//! when the battle is ready; the output worker never reads the disc.
use capsule_audio::adx::AdxStream;
use capsule_audio::bank::SampleBank;
use capsule_audio::mixer::{Effect, EffectLayer, EffectOrigin, PendingSound, SoundMixer};
use capsule_audio::stream::Repeat;
use capsule_content::asset::{AssetName, AssetReference};
use capsule_content::definition::audio::{SoundDefinition, SoundName};
use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::Battle;
use capsule_simulation::unit::UnitSound;
use std::collections::HashMap;
use std::time::Duration;

pub struct Audio<'a> {
    banks: HashMap<(AssetName, AssetName), SampleBank>,
    sounds: HashMap<SoundName, (usize, &'a SoundDefinition)>,
    #[cfg(target_os = "vita")]
    worker: Option<output::Worker>,
    #[cfg(not(target_os = "vita"))]
    mixer: SoundMixer,
}

pub struct Prepared<'a> {
    banks: HashMap<(AssetName, AssetName), SampleBank>,
    sounds: HashMap<SoundName, (usize, &'a SoundDefinition)>,
    mixer: SoundMixer,
}

impl<'a> Prepared<'a> {
    pub fn load(lib: &'a ContentLibrary, music: Option<u32>) -> Self {
        let mut banks = HashMap::new();
        let mut sounds = HashMap::new();
        let read = |name: &AssetName| lib.assets.read(&AssetReference::whole(name.clone())).ok();
        for (i, (id, definition)) in lib.sounds.iter().enumerate() {
            sounds.insert(SoundName::Named(id.to_string()), (i, definition));
            if let Some(number) = definition.number {
                sounds.insert(SoundName::Number(number), (i, definition));
            }
            for layer in &definition.layers {
                let Some(bank) = &layer.bank else { continue };
                let key = (layer.file.clone(), bank.file.clone());
                if !banks.contains_key(&key)
                    && let Some(desc) = read(&bank.file)
                    && let Some(samples) = read(&layer.file)
                    && let Ok(bank) = SampleBank::parse(&desc, samples.into())
                {
                    banks.insert(key, bank);
                }
            }
        }
        let mut mixer = SoundMixer::new(48000, false);
        if let Some(number) = music
            && let Some(track) = lib.musics.values().find(|m| m.number == Some(number.into()))
            && let Some(bytes) = read(&track.file)
            && let Ok(stream) = AdxStream::open(
                bytes.into(),
                track.repeats.map(|part| Repeat {
                    start: part.start,
                    end: part.end,
                }),
            )
        {
            mixer.play_music(PendingSound::ready(Box::new(stream)), track.volume * 0.55);
        }
        Self { banks, sounds, mixer }
    }

    pub fn start(self) -> Audio<'a> {
        checkpoint!("Loaded {} audio banks", self.banks.len());
        Audio {
            banks: self.banks,
            sounds: self.sounds,
            #[cfg(target_os = "vita")]
            worker: output::Worker::start(self.mixer),
            #[cfg(not(target_os = "vita"))]
            mixer: self.mixer,
        }
    }
}

impl<'a> Audio<'a> {
    #[cfg(not(target_os = "vita"))]
    pub fn new(lib: &'a ContentLibrary, music: Option<u32>) -> Self {
        Prepared::load(lib, music).start()
    }

    pub fn tick(&mut self, battle: &Battle) -> usize {
        let mut count = 0;
        for event in battle.sounds() {
            let UnitSound::Played { sound, .. } = &event.sound else {
                continue;
            };
            let Some(&(index, def)) = self.sounds.get(sound) else {
                continue;
            };
            let layers: Vec<_> = def
                .layers
                .iter()
                .filter_map(|layer| {
                    let bank = layer.bank.as_ref()?;
                    let samples = self.banks.get(&(layer.file.clone(), bank.file.clone()))?;
                    let stream = samples.open(bank.entry.unwrap_or_default()).ok()?;
                    Some(EffectLayer {
                        sound: PendingSound::ready(Box::new(stream)),
                        volume: layer.volume,
                        pan: layer.pan,
                        release: Duration::from_secs_f64(layer.release.max(0.)),
                        channel: layer.channel,
                        is_exclusive: layer.is_exclusive,
                        priority: layer.priority,
                    })
                })
                .collect();
            if layers.is_empty() {
                continue;
            }
            let origin = EffectOrigin {
                owner: event.unit.map_or(0, |id| id.index() + 1),
                ..Default::default()
            };
            let effect = Effect {
                sound: index,
                origin,
                layers,
            };
            #[cfg(target_os = "vita")]
            if let Some(worker) = &self.worker {
                worker.queue(effect);
            }
            #[cfg(not(target_os = "vita"))]
            self.mixer.play_effect(effect);
            count += 1;
        }
        #[cfg(not(target_os = "vita"))]
        self.mixer.render(&mut [[0.; 2]; 800]);
        count
    }
}

#[cfg(target_os = "vita")]
mod output {
    use super::{Effect, SoundMixer};
    use std::{sync::mpsc, thread};

    unsafe extern "C" {
        fn sceAudioOutOpenPort(kind: i32, len: u32, rate: i32, mode: i32) -> i32;
        fn sceAudioOutOutput(port: i32, data: *const i16) -> i32;
        fn sceAudioOutReleasePort(port: i32) -> i32;
    }

    pub struct Worker {
        sender: Option<mpsc::SyncSender<Effect>>,
        thread: Option<thread::JoinHandle<()>>,
    }

    impl Worker {
        pub fn start(mut mixer: SoundMixer) -> Option<Self> {
            let (sender, receiver) = mpsc::sync_channel(32);
            let thread = thread::Builder::new()
                .stack_size(512 * 1024)
                .spawn(move || {
                    // MAIN, 1024 frames of interleaved stereo signed 16-bit at 48 kHz.
                    let port = unsafe { sceAudioOutOpenPort(0, 1024, 48000, 1) };
                    checkpoint!("Audio port result: {port}");
                    if port < 0 {
                        return;
                    }
                    let mut frames = [[0.; 2]; 1024];
                    let mut pcm = [[0i16; 2048]; 2];
                    let mut current = 0;
                    'play: loop {
                        loop {
                            match receiver.try_recv() {
                                Ok(effect) => mixer.play_effect(effect),
                                Err(mpsc::TryRecvError::Empty) => break,
                                Err(mpsc::TryRecvError::Disconnected) => break 'play,
                            }
                        }
                        mixer.render(&mut frames);
                        for (out, &value) in pcm[current].iter_mut().zip(frames.as_flattened()) {
                            *out = (value * 32767.) as i16;
                        }
                        // Double buffer: keep the previous submission alive until the next returns.
                        let result = unsafe { sceAudioOutOutput(port, pcm[current].as_ptr()) };
                        if result < 0 {
                            checkpoint!("Audio output error: {result}");
                            break;
                        }
                        current ^= 1;
                    }
                    unsafe {
                        sceAudioOutOutput(port, std::ptr::null());
                        sceAudioOutReleasePort(port);
                    }
                })
                .map_err(|e| checkpoint!("Audio thread failed: {e}"))
                .ok()?;
            Some(Self {
                sender: Some(sender),
                thread: Some(thread),
            })
        }
        pub fn queue(&self, effect: Effect) {
            if let Some(sender) = &self.sender {
                let _ = sender.try_send(effect);
            }
        }
    }
    impl Drop for Worker {
        fn drop(&mut self) {
            self.sender.take();
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }
}
