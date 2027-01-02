//! Read the banks and prepare the mixer during loading. Only start playback
//! when the battle is ready; the output worker never reads the disc.
use capsule_audio::adx::AdxStream;
use capsule_audio::bank::SampleBank;
use capsule_audio::mixer::{Effect, EffectLayer, EffectOrigin, PendingSound, SoundMixer};
use capsule_audio::stream::Repeat;
use capsule_content::asset::{AssetName, AssetReference};
use capsule_content::definition::audio::{SoundDefinition, SoundName};
use capsule_content::library::ContentLibrary;
use capsule_simulation::sound::{HeldSounds, SoundPlace};
use capsule_simulation::unit::UnitSound;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
#[cfg(any(target_os = "vita", feature = "preview"))]
mod speech;
#[cfg(any(target_os = "vita", feature = "preview"))]
pub(crate) mod waves;
#[cfg(any(target_os = "vita", feature = "preview"))]
use speech::Voices;
#[cfg(any(vita_debugger, feature = "preview"))]
mod room;
mod spatial;

pub(crate) enum Cue {
    #[cfg(any(target_os = "vita", feature = "preview"))]
    Voice(capsule_audio::mixer::Speech),
    #[cfg(any(target_os = "vita", feature = "preview"))]
    Silence(Duration),
    Effect(Effect),
    EndEffect {
        sound: usize,
        owner: usize,
    },
    HoldMusic(bool),
    #[cfg(any(target_os = "vita", feature = "preview", test))]
    Hush(bool),
    Music(PendingSound, f32),
    #[cfg(any(target_os = "vita", feature = "preview"))]
    Change(PendingSound, f32, Duration),
    #[cfg(any(target_os = "vita", feature = "preview"))]
    Levels(capsule_audio::mixer::Levels, bool),
    #[cfg(any(target_os = "vita", feature = "preview"))]
    Fade(Duration),
    #[cfg(any(target_os = "vita", feature = "preview"))]
    Finish,
}

impl Cue {
    fn play(self, mixer: &mut SoundMixer) {
        match self {
            #[cfg(any(target_os = "vita", feature = "preview"))]
            Self::Voice(speech) => mixer.speak(speech),
            #[cfg(any(target_os = "vita", feature = "preview"))]
            Self::Silence(duration) => mixer.silence_voices(duration),
            Self::Effect(effect) => mixer.play_effect(effect),
            Self::EndEffect { sound, owner } => mixer.end_effect(sound, owner),
            Self::HoldMusic(hold) => mixer.hold_music(hold),
            #[cfg(any(target_os = "vita", feature = "preview", test))]
            Self::Hush(paused) => {
                let length = Duration::from_millis(500);
                if paused {
                    mixer.silence_voices(length);
                    mixer.end_effects();
                }
                mixer.fade_music(capsule_audio::mixer::MusicFade {
                    share: if paused { 0.25 } else { 1. },
                    length,
                    ends: false,
                });
            }
            Self::Music(track, volume) => mixer.play_music(track, volume),
            #[cfg(any(target_os = "vita", feature = "preview"))]
            Self::Change(track, volume, duration) => mixer.change_music(track, volume, duration),
            #[cfg(any(target_os = "vita", feature = "preview"))]
            Self::Levels(levels, mono) => {
                mixer.set_levels(levels);
                mixer.set_mono(mono);
            }
            #[cfg(any(target_os = "vita", feature = "preview"))]
            Self::Finish => {
                // Leave any final battle line audible over the banner.
                mixer.end_effects();
                mixer.hold_music(false);
                mixer.fade_music(capsule_audio::mixer::MusicFade {
                    share: 0.,
                    length: Duration::from_secs_f64(32. / 60.),
                    ends: true,
                });
            }
            #[cfg(any(target_os = "vita", feature = "preview"))]
            Self::Fade(length) => {
                mixer.end_effects();
                mixer.silence_voices(Duration::from_millis(100));
                mixer.fade_music(capsule_audio::mixer::MusicFade {
                    share: 0.,
                    length,
                    ends: true,
                });
            }
        }
    }
}

fn music_bytes(lib: &ContentLibrary, number: u32) -> Option<Arc<[u8]>> {
    let music = lib.musics.values().find(|m| m.number == Some(number.into()))?;
    lib.assets
        .read(&AssetReference::whole(music.file.clone()))
        .ok()
        .map(Into::into)
}

fn stream(lib: &ContentLibrary, number: u32, bytes: Arc<[u8]>) -> Option<(AdxStream, f32)> {
    let music = lib.musics.values().find(|m| m.number == Some(number.into()))?;
    let stream = AdxStream::open(
        bytes,
        music.repeats.map(|part| Repeat {
            start: part.start,
            end: part.end,
        }),
    )
    .ok()?;
    Some((stream, music.volume * 0.55))
}

fn track(lib: &ContentLibrary, number: u32, share: f32, bytes: Arc<[u8]>) -> Option<Cue> {
    let (stream, volume) = stream(lib, number, bytes)?;
    Some(Cue::Music(PendingSound::ready(Box::new(stream)), volume * share))
}

// Verify that the mixer advances the battle stream after VS, separately
// from the intro, effects and voices. Never write to the card in decode().
#[cfg(vita_debugger)]
#[derive(Debug)]
struct BattleStream {
    source: AdxStream,
    decoded: Arc<std::sync::atomic::AtomicU32>,
}

#[cfg(vita_debugger)]
impl capsule_audio::stream::SoundStream for BattleStream {
    fn rate(&self) -> u32 {
        self.source.rate()
    }
    fn is_mono(&self) -> bool {
        self.source.is_mono()
    }
    fn decode(&mut self, frames: &mut Vec<[f32; 2]>) {
        let start = frames.len();
        self.source.decode(frames);
        self.decoded.fetch_add(
            (frames.len() - start) as u32,
            std::sync::atomic::Ordering::Relaxed,
        );
    }
}

#[cfg(any(target_os = "vita", feature = "preview"))]
pub(crate) struct BattleTrack {
    cue: Cue,
    #[cfg(vita_debugger)]
    decoded: Arc<std::sync::atomic::AtomicU32>,
}

#[cfg(any(target_os = "vita", feature = "preview"))]
pub(crate) fn battle_music(lib: &ContentLibrary, number: u32) -> Option<BattleTrack> {
    let (source, volume) = stream(lib, number, music_bytes(lib, number)?)?;
    #[cfg(vita_debugger)]
    let decoded = Arc::new(std::sync::atomic::AtomicU32::new(0));
    #[cfg(vita_debugger)]
    let source = BattleStream {
        source,
        decoded: decoded.clone(),
    };
    Some(BattleTrack {
        cue: Cue::Music(PendingSound::ready(Box::new(source)), volume),
        #[cfg(vita_debugger)]
        decoded,
    })
}

pub struct Audio<'a> {
    #[cfg(any(target_os = "vita", feature = "preview"))]
    waves: Option<Box<waves::Waves>>,
    #[cfg(any(target_os = "vita", feature = "preview"))]
    voices: Option<Voices>,
    #[cfg(any(target_os = "vita", feature = "preview"))]
    tracks: HashMap<u32, Arc<[u8]>>,
    banks: HashMap<(AssetName, AssetName), SampleBank>,
    sounds: HashMap<SoundName, (usize, &'a SoundDefinition)>,
    held: HeldSounds,
    music_held: bool,
    #[cfg(vita_debugger)]
    battle_track: Option<(u32, Arc<std::sync::atomic::AtomicU32>)>,
    #[cfg(target_os = "vita")]
    worker: Option<output::Worker>,
    #[cfg(not(target_os = "vita"))]
    mixer: SoundMixer,
}

pub struct Prepared {
    #[cfg(any(target_os = "vita", feature = "preview"))]
    waves: Option<Box<waves::Waves>>,
    banks: HashMap<(AssetName, AssetName), SampleBank>,
    mixer: SoundMixer,
    #[cfg(any(target_os = "vita", feature = "preview"))]
    tracks: HashMap<u32, Arc<[u8]>>,
}

impl Prepared {
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub fn battle(lib: &ContentLibrary, music: Option<u32>, intro: bool) -> Self {
        if !intro {
            return Self::load(lib, music);
        }
        let mut audio = Self::load(lib, Some(5));
        if let Some(n) = music
            && let Some(data) = music_bytes(lib, n)
        {
            audio.tracks.insert(n, data);
        }
        audio
    }
    pub fn load(lib: &ContentLibrary, music: Option<u32>) -> Self {
        let mut banks = HashMap::new();
        let read = |name: &AssetName| lib.assets.read(&AssetReference::whole(name.clone())).ok();
        for definition in lib.sounds.values() {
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
        if let Some(cue) = music.and_then(|n| track(lib, n, 1., music_bytes(lib, n)?)) {
            cue.play(&mut mixer);
        }
        Self {
            #[cfg(any(target_os = "vita", feature = "preview"))]
            waves: None,
            banks,
            mixer,
            #[cfg(any(target_os = "vita", feature = "preview"))]
            tracks: Default::default(),
        }
    }

    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub fn menu(lib: &ContentLibrary) -> Self {
        let mut prepared = Self::load(lib, None);
        for n in [27, 29] {
            if let Some(bytes) = music_bytes(lib, n) {
                prepared.tracks.insert(n, bytes);
            }
        }
        prepared
    }

    // Configure the mixer before the Vita output thread can render its first buffer.
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub fn with_cue(mut self, cue: Cue) -> Self {
        cue.play(&mut self.mixer);
        self
    }

    pub fn start(self, lib: &ContentLibrary) -> Audio<'_> {
        let mut sounds = HashMap::new();
        for (i, (id, definition)) in lib.sounds.iter().enumerate() {
            sounds.insert(SoundName::Named(id.to_string()), (i, definition));
            if let Some(number) = definition.number {
                sounds.insert(SoundName::Number(number), (i, definition));
            }
        }
        checkpoint!("Loaded {} audio banks", self.banks.len());
        Audio {
            #[cfg(any(target_os = "vita", feature = "preview"))]
            waves: self.waves,
            #[cfg(any(target_os = "vita", feature = "preview"))]
            voices: None,
            banks: self.banks,
            sounds,
            held: HeldSounds::new(lib),
            music_held: false,
            #[cfg(vita_debugger)]
            battle_track: None,
            #[cfg(any(target_os = "vita", feature = "preview"))]
            tracks: self.tracks,
            #[cfg(target_os = "vita")]
            worker: output::Worker::start(self.mixer),
            #[cfg(not(target_os = "vita"))]
            mixer: self.mixer,
        }
    }
}

impl<'a> Audio<'a> {
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub(crate) fn start_battle_music(&mut self, number: u32, track: Option<BattleTrack>) {
        let Some(track) = track else {
            checkpoint!("Battle music: failed to open track {number}");
            return;
        };
        #[cfg(vita_debugger)]
        {
            self.battle_track = Some((number, track.decoded));
        }
        self.send(track.cue);
    }

    #[cfg(vita_debugger)]
    pub(crate) fn report_music(&self) {
        if let Some((number, decoded)) = &self.battle_track {
            checkpoint!(
                "Battle music: track {number}, {} source frames decoded",
                decoded.load(std::sync::atomic::Ordering::Relaxed)
            );
        }
    }

    #[cfg(not(target_os = "vita"))]
    pub fn new(lib: &'a ContentLibrary, music: Option<u32>) -> Self {
        Prepared::load(lib, music).start(lib)
    }

    pub(crate) fn send(&mut self, cue: Cue) {
        #[cfg(target_os = "vita")]
        if let Some(worker) = &self.worker {
            worker.queue(cue);
        }
        #[cfg(not(target_os = "vita"))]
        cue.play(&mut self.mixer);
    }

    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub fn music(&mut self, lib: &ContentLibrary, number: u32, share: f32) {
        let bytes = self
            .tracks
            .get(&number)
            .cloned()
            .or_else(|| music_bytes(lib, number));
        if let Some(cue) = bytes.and_then(|bytes| track(lib, number, share, bytes)) {
            self.send(cue);
        }
    }

    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub fn fade(&mut self) {
        self.fade_ticks(32);
    }

    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub fn fade_ticks(&mut self, ticks: u32) {
        self.send(Cue::Fade(Duration::from_secs_f64(f64::from(ticks) / 60.)));
    }

    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    pub fn render_samples(&mut self, frames: &mut [[f32; 2]]) {
        self.mixer.render(frames);
    }

    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub fn sound(&mut self, number: i64) {
        self.effect(&SoundName::Number(number), 0, SoundPlace::everywhere());
    }

    fn effect(&mut self, sound: &SoundName, owner: usize, place: SoundPlace) -> bool {
        let Some(&(index, def)) = self.sounds.get(sound) else {
            return false;
        };
        // Some bank commands consist solely of a release (jets, charge,
        // treads, etc.). Stop the matching owner's loop before any new layers.
        let mut ended = false;
        for id in &def.ends {
            if let Some(&(sound, _)) = self.sounds.get(&SoundName::Named(id.to_string())) {
                self.send(Cue::EndEffect { sound, owner });
                ended = true;
            }
        }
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
            return ended;
        }
        let origin = EffectOrigin {
            owner,
            volume: place.volume,
            pan: place.pan,
        };
        let effect = Effect {
            sound: index,
            origin,
            layers,
        };
        self.send(Cue::Effect(effect));
        true
    }

    #[cfg(any(target_os = "vita", feature = "preview", test))]
    pub(crate) fn hush(&mut self, paused: bool) {
        if paused {
            self.held.clear();
            #[cfg(any(target_os = "vita", feature = "preview"))]
            self.stop_speaking(true);
        }
        self.send(Cue::Hush(paused));
    }

    pub fn tick(&mut self, scene: &crate::game::Match) -> usize {
        let count = self.battle_sounds(scene);
        #[cfg(not(target_os = "vita"))]
        self.mixer.render(&mut [[0.; 2]; 800]);
        count
    }

    fn battle_sounds(&mut self, scene: &crate::game::Match) -> usize {
        let battle = &scene.battle;
        if self.music_held != battle.time_is_stopped() {
            self.music_held = battle.time_is_stopped();
            self.send(Cue::HoldMusic(self.music_held));
        }
        #[cfg(any(target_os = "vita", feature = "preview"))]
        if self.waves.is_some() {
            self.follow_waves(battle);
        }
        let mut count = 0;
        let mut listener = None;
        for event in battle.sounds() {
            let owner = event.unit.map_or(0, |id| id.index() + 1);
            let mut place = |near| {
                event.position.map_or_else(SoundPlace::everywhere, |position| {
                    listener
                        .get_or_insert_with(|| spatial::Listener::new(scene))
                        .place(position, event.unit, near)
                })
            };
            match &event.sound {
                UnitSound::Played { sound, is_near } => {
                    count += usize::from(self.effect(sound, owner, place(*is_near)))
                }
                UnitSound::Held(name) => {
                    if let Some(held) = self.held.find(name) {
                        for change in self.held.hold(owner, name, place(held.is_near), 60) {
                            count += usize::from(self.effect(&change.sound, change.owner, change.place));
                        }
                    }
                }
                UnitSound::Restarted(name) => {
                    if let Some(held) = self.held.find(name)
                        && let Some(change) = self.held.restart(owner, name, place(held.is_near))
                    {
                        count += usize::from(self.effect(&change.sound, change.owner, change.place));
                    }
                }
                _ => (),
            }
        }
        for change in self.held.advance() {
            count += usize::from(self.effect(&change.sound, change.owner, change.place));
        }
        count
    }
}

#[cfg(all(test, feature = "preview", not(target_os = "vita")))]
#[test]
#[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
fn quick_versus_music_replaces_the_faded_intro_for_every_disc_track() -> anyhow::Result<()> {
    use anyhow::Context;
    let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
    let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
    let game = crate::game::Game::load(
        crate::paths(disc.into(), "../../content"),
        std::path::Path::new(&cache),
    )?;
    let lib = &game.library;
    let rows = &game.table("battle_musics")?.rows;
    assert_eq!(rows.len(), 9);
    let mut audio = Prepared::load(lib, None).start(lib);
    let mut frames = vec![[0.; 2]; 48_000];
    for seed in (1u64 << 40)..(1u64 << 40) + rows.len() as u64 {
        let plan = game.setup(game.defaults(), seed)?;
        let number = plan.music.context("Silent quick Versus")?;
        assert_eq!(
            Some(i64::from(number)),
            rows[(seed % rows.len() as u64) as usize]["music"].as_integer()
        );
        audio.music(lib, 5, 1.);
        audio.fade_ticks(32);
        audio.render_samples(&mut frames);
        assert!(frames[32_000..].iter().all(|&f| f == [0.; 2]));
        audio.start_battle_music(number, battle_music(lib, number));
        audio.render_samples(&mut frames);
        assert!(
            frames.as_flattened().iter().any(|v| v.abs() > 0.001),
            "Silent track {number}"
        );
    }
    for (i, id) in game.missions.iter().enumerate() {
        let mut choice = game.defaults();
        choice.mission = Some(i);
        assert_eq!(game.setup(choice, 42)?.music, lib.missions[id].battle.music);
    }
    Ok(())
}

#[cfg(target_os = "vita")]
mod output {
    use super::{Cue, SoundMixer};
    use std::{sync::mpsc, thread};

    unsafe extern "C" {
        fn sceAudioOutOpenPort(kind: i32, len: u32, rate: i32, mode: i32) -> i32;
        fn sceAudioOutOutput(port: i32, data: *const i16) -> i32;
        fn sceAudioOutReleasePort(port: i32) -> i32;
    }

    pub struct Worker {
        sender: Option<mpsc::SyncSender<Cue>>,
        thread: Option<thread::JoinHandle<()>>,
    }

    impl Worker {
        pub fn start(mut mixer: SoundMixer) -> Option<Self> {
            let (sender, receiver) = mpsc::sync_channel::<Cue>(64);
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
                                Ok(cue) => cue.play(&mut mixer),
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
        pub fn queue(&self, effect: Cue) {
            if let Some(sender) = &self.sender {
                // Dropping a stop command can leave looping bank samples
                // playing forever. Only discard starts on queue saturation.
                if let Err(mpsc::TrySendError::Full(cue)) = sender.try_send(effect)
                    && !matches!(cue, Cue::Effect(_))
                {
                    let _ = sender.send(cue);
                }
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
