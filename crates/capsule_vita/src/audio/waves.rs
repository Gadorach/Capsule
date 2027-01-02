//! Scripted lines and track changes carried by Story waves. Read just the
//! recordings the mission needs, before the simulation takes the mixer.
use super::*;
use capsule_audio::{
    mixer::Speech,
    voices::{VoiceOrder, VoiceRegister},
};
use capsule_content::definition::{
    audio::MouthStep,
    battle::{BattlePlan, WaveAct},
    common::DefinitionId,
};
use capsule_simulation::{
    battle::{Battle, BattleEvent},
    unit::UnitId,
};
use std::collections::BTreeMap;
mod chatter;
pub(crate) mod verdict;
use chatter::Chatter;

#[derive(Clone)]
struct Clip {
    speaker: usize,
    volume: f32,
    bytes: Arc<[u8]>,
    mouth: Arc<[MouthStep]>,
    ticks: u32,
}

impl Clip {
    fn cue(&self, channel: usize) -> Option<Cue> {
        let stream = AdxStream::open(self.bytes.clone(), None).ok()?;
        Some(Cue::Voice(Speech {
            channel,
            sound: PendingSound::ready(Box::new(stream)),
            volume: self.volume,
        }))
    }
    fn load(lib: &ContentLibrary, id: &DefinitionId, text: u32) -> Option<Self> {
        let speaker = lib.look_alike(id)?;
        Self::recording(lib, speaker, &text.to_string())
    }
    fn recording(lib: &ContentLibrary, speaker: i64, key: &str) -> Option<Self> {
        let voice = lib.voices.values().find(|v| v.number == Some(speaker))?;
        let line = voice.clips.get(key)?;
        let bytes: Arc<[u8]> = lib
            .assets
            .read(&AssetReference::whole(line.file.clone()))
            .ok()?
            .into();
        let sound = AdxStream::open(bytes.clone(), None).ok()?;
        let h = sound.header();
        let ticks = line.length.map_or_else(
            || (h.frame_count * 60).div_ceil(u64::from(h.rate)) as u32,
            |ms| (u32::from(ms) * 60).div_ceil(1000),
        );
        Some(Self {
            speaker: usize::try_from(speaker).ok()?,
            volume: line.volume,
            bytes,
            mouth: line.mouth.clone().into(),
            ticks,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Face {
    pub speaker: usize,
    pub picture: usize,
    pub height: u32,
}
struct Active {
    unit: UnitId,
    leader: Option<DefinitionId>,
    mouth: Arc<[MouthStep]>,
    age: u32,
    ticks: u32,
    face: Face,
}
impl Active {
    fn new(unit: UnitId, leader: Option<DefinitionId>, clip: &Clip) -> Self {
        Self {
            unit,
            leader,
            mouth: clip.mouth.clone(),
            age: 0,
            ticks: clip.ticks,
            face: Face {
                speaker: clip.speaker,
                picture: 0,
                height: 0,
            },
        }
    }
    fn advance(&mut self, battle: &Battle) -> bool {
        if battle.outcome().is_some()
            || battle
                .unit(self.unit)
                .is_none_or(|u| u.spawn().commander != self.leader)
        {
            return false;
        }
        if self.age >= self.ticks {
            self.face.picture = 0;
            self.face.height = self.face.height.saturating_sub(1);
        } else {
            self.face.height = (self.face.height + 1).min(4);
            self.face.picture = MouthStep::picture_at(&self.mouth, f64::from(self.age) / 60.)
                .unwrap_or(self.age / 3 % 2) as usize;
        }
        self.age += 1;
        self.face.height > 0
    }
}

#[derive(Default)]
pub(crate) struct Waves {
    chatter: Option<Chatter>,
    burst: Option<crate::burst::Show>,
    clips: BTreeMap<DefinitionId, BTreeMap<u32, Clip>>,
    changes: BTreeMap<u32, (PendingSound, f32)>,
    finale: Option<u32>,
    register: VoiceRegister,
    active: [Option<Active>; 2],
}

impl Waves {
    fn load(lib: &ContentLibrary, plan: &BattlePlan) -> Self {
        let mut waves = Self::default();
        let mut music = std::collections::BTreeSet::new();
        for step in plan.teams.iter().flat_map(|t| t.waves.iter().flatten()) {
            match &step.act {
                WaveAct::Speak { commander, text, .. } => {
                    let clips = waves.clips.entry(commander.clone()).or_default();
                    if !clips.contains_key(text) {
                        if let Some(clip) = Clip::load(lib, commander, *text) {
                            clips.insert(*text, clip);
                        } else {
                            checkpoint!("Missing wave voice {commander}:{text}");
                        }
                    }
                }
                WaveAct::Music { number } => {
                    music.insert(*number);
                }
                _ => (),
            }
        }
        if plan.borgs().any(|id| id.as_str() == "pl0e04") {
            // The garrison calls the single-entry final_music list.
            waves.finale = lib
                .free_tables
                .iter()
                .find(|(id, _)| id.as_str() == "final_music")
                .and_then(|(_, t)| t.rows.first())
                .and_then(|r| r.get("music"))
                .and_then(toml::Value::as_integer)
                .and_then(|n| n.try_into().ok());
            music.extend(waves.finale);
        }
        for n in music {
            if let Some(Cue::Music(sound, volume)) =
                music_bytes(lib, n).and_then(|bytes| track(lib, n, 1., bytes))
            {
                waves.changes.insert(n, (sound, volume));
            }
        }
        waves
    }
    fn changed(&mut self, number: u32, ticks: u32) -> Option<Cue> {
        let (sound, volume) = self.changes.remove(&number)?;
        Some(Cue::Change(
            sound,
            volume,
            Duration::from_secs_f64(f64::from(ticks) / 60.),
        ))
    }
    fn event(&mut self, battle: &Battle, event: &BattleEvent) -> Option<Cue> {
        match event {
            BattleEvent::MusicChanged { number } => self.changed(*number, 32),
            BattleEvent::MusicCalled(call) if call.list == "final_music" => {
                self.changed(self.finale?, call.fade_ticks)
            }
            BattleEvent::Spoke {
                commander,
                text,
                shows_face,
            } => {
                let clip = self.clips.get(commander)?.get(text)?;
                let channel = self
                    .register
                    .speak(VoiceOrder {
                        speaker: Some(clip.speaker),
                        priority: 255,
                        ticks: Some(clip.ticks),
                    })
                    .channel;
                self.active[channel] = None;
                if *shows_face
                    && clip.speaker <= 13
                    && let Some((id, u)) = battle.units().find(|(_, u)| {
                        let spawn = u.spawn();
                        spawn.commander.as_ref() == Some(commander)
                            || (clip.speaker == 0 && spawn.commander.is_none() && spawn.mind.is_none())
                    })
                {
                    self.active[channel] = Some(Active::new(id, u.spawn().commander.clone(), clip));
                }
                clip.cue(channel)
            }
            _ => None,
        }
    }
}

impl Prepared {
    pub(crate) fn burst(&self) -> Option<&crate::burst::Show> {
        self.waves.as_ref()?.burst.as_ref()
    }

    pub(crate) fn mission(mut self, lib: &ContentLibrary, plan: &BattlePlan) -> Self {
        self.waves = Some(Waves::mission(lib, plan));
        self
    }
}
impl Waves {
    pub(crate) fn mission(lib: &ContentLibrary, plan: &BattlePlan) -> Box<Self> {
        let mut waves = Waves::load(lib, plan);
        if !waves.clips.is_empty() || !waves.changes.is_empty() {
            checkpoint!(
                "Wave audio: {} lines, {} music changes",
                waves.clips.values().map(BTreeMap::len).sum::<usize>(),
                waves.changes.len()
            );
        }
        waves.burst = crate::burst::Show::load(lib)
            .inspect_err(|e| checkpoint!("Burst portraits unavailable: {e:#}"))
            .ok();
        Box::new(waves)
    }
}
impl Audio<'_> {
    pub(crate) fn set_mission(&mut self, waves: Option<Box<Waves>>) {
        self.waves = waves;
    }

    pub(crate) fn burst(&self) -> Option<&crate::burst::Show> {
        self.waves.as_ref()?.burst.as_ref()
    }

    /// The loader borrows this battle's library. Drop its request sender
    /// before joining it, even when the battle exits through pause or error.
    pub(crate) fn during_battle<T>(
        mut self,
        lib: &ContentLibrary,
        rules: capsule_content::definition::audio::VoiceRules,
        leaders: bool,
        seed: u64,
        run: impl FnOnce(&mut Self) -> T,
    ) -> (Self, T) {
        std::thread::scope(move |scope| {
            self.waves.get_or_insert_with(Default::default).chatter =
                Chatter::new(scope, lib, rules, leaders, seed);
            let result = run(&mut self);
            self.waves = None;
            (self, result)
        })
    }

    pub(crate) fn stop_speaking(&mut self, keep_talks: bool) {
        if let Some(waves) = &mut self.waves {
            waves.register = VoiceRegister::default();
            waves.active = [None, None];
            if let Some(chatter) = &mut waves.chatter {
                chatter.clear(keep_talks);
            }
        }
    }

    pub(super) fn follow_waves(&mut self, battle: &Battle) {
        let Some(mut waves) = self.waves.take() else {
            return;
        };
        waves.register.advance();
        if let Some(chatter) = &mut waves.chatter {
            chatter.units(battle, &mut waves.register);
        }
        for event in battle.events() {
            if let Some(cue) = waves.event(battle, event) {
                self.send(cue);
            }
        }
        let call = waves
            .burst
            .as_mut()
            .and_then(|show| show.advance(battle, battle.shown_team()));
        if let Some(chatter) = &mut waves.chatter {
            chatter.converse(&mut waves.register);
            if let Some(call) = call {
                chatter.say(
                    battle,
                    &mut waves.register,
                    call.unit,
                    call.occasion.into(),
                    call.variant,
                );
            }
            chatter.receive(battle, &mut waves.register, &mut waves.active, self);
        }
        for face in &mut waves.active {
            if face.as_mut().is_some_and(|f| !f.advance(battle)) {
                *face = None;
            }
        }
        self.waves = Some(waves);
    }
    pub(crate) fn faces(&self) -> [Option<Face>; 2] {
        std::array::from_fn(|i| Some(self.waves.as_ref()?.active[i].as_ref()?.face))
    }

    pub(crate) fn portraits(&self) -> [Option<crate::burst::Portrait>; 2] {
        self.waves
            .as_ref()
            .and_then(|w| w.burst.as_ref())
            .map_or([None, None], crate::burst::Show::portraits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    use anyhow::{Context, Result};
    use capsule_simulation::input::UnitCommand;

    pub(super) fn game() -> Result<Game> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        Game::load(
            crate::paths(disc.into(), "../../content"),
            std::path::Path::new(&cache),
        )
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn burst_calls_follow_the_deployed_ally_and_stop_on_a_team_change() -> Result<()> {
        use capsule_simulation::sound::{BattleSpeakers, BattleVoices, SpeechRequest};
        let game = game()?;
        let lib = &game.library;
        let mut selection = game.defaults();
        selection.mission = Some(4);
        for ally in [None, Some(2)] {
            let mut plan = game.setup(selection, 42)?;
            let players = &mut plan.teams[0].commanders;
            players.truncate(1);
            if ally.is_some() {
                let mut partner = players[0].clone();
                partner.is_player = false;
                partner.commander = Some("commander_02".parse()?);
                players.push(partner);
            }
            let scene = game.deploy(plan, 42, true)?;
            let battle = &scene.battle;
            let mut show = crate::burst::Show::load(lib)?;
            let speakers = BattleSpeakers::new(lib, battle.rules().definition().sounds.voices, true);
            let mut voices = BattleVoices::new(lib, fastrand::Rng::with_seed(42));
            let mut heard = Vec::new();
            for tick in 1..=120 {
                if let Some(call) = show.advance(battle, Some(0)) {
                    let request = SpeechRequest {
                        unit: call.unit.index(),
                        speaker: speakers.of(battle.unit(call.unit).unwrap()),
                        occasion: call.occasion.into(),
                        variant: call.variant,
                    };
                    let line = voices
                        .choose(&request)
                        .with_context(|| format!("Missing {request:?}"))?;
                    let clip = Clip::recording(lib, line.speaker, &line.clip).context("Burst recording")?;
                    assert!(clip.ticks > 0 && clip.cue(0).is_some());
                    heard.push((tick, clip.speaker, call.occasion, call.variant));
                }
                let poses = show.portraits().map(|p| p.map(|p| p.number));
                assert_eq!(poses, if tick <= 47 { [Some(0), ally] } else { [None, None] });
            }
            if let Some(ally) = ally {
                assert_eq!(
                    heard,
                    [
                        (1, 0, "partner_burst", Some(ally)),
                        (41, ally, "burst_answer", None)
                    ]
                );
            } else {
                assert_eq!(heard, [(1, 0, "burst", None)]);
            }
            assert!(show.advance(battle, None).is_none());
            assert!(show.advance(battle, Some(0)).is_some());
            for _ in 0..60 {
                assert!(show.advance(battle, Some(1)).is_none());
                assert!(show.portraits().iter().all(Option::is_none));
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn wave_recordings_and_faces_are_available_in_every_mission() -> Result<()> {
        let game = game()?;
        let lib = &game.library;
        let mut spoken = 0;
        let mut changed = 0;
        let mut bosses = 0;
        let mut mouths = BTreeMap::new();
        let mut peak = 0;
        for (id, mission) in &lib.missions {
            let plan = &mission.battle;
            let mut waves = Waves::load(lib, plan);
            let bytes = waves
                .clips
                .values()
                .flat_map(|clips| clips.values())
                .map(|c| c.bytes.len())
                .sum::<usize>();
            peak = peak.max(bytes);
            for step in plan.teams.iter().flat_map(|t| t.waves.iter().flatten()) {
                match &step.act {
                    WaveAct::Speak {
                        commander,
                        text,
                        shows_face,
                        ..
                    } => {
                        let clip = waves.clips[commander]
                            .get(text)
                            .with_context(|| format!("{id}: {commander} clip {text}"))?;
                        assert!(clip.ticks > 0);
                        if *shows_face {
                            let last = clip
                                .mouth
                                .iter()
                                .map(|m| m.picture)
                                .filter(|&frame| frame != u32::MAX)
                                .max()
                                .unwrap_or(1);
                            let max = mouths.entry(clip.speaker).or_insert(0u32);
                            *max = (*max).max(last);
                        }
                        spoken += 1;
                    }
                    WaveAct::Music { number } => {
                        assert!(
                            matches!(waves.changed(*number, 32), Some(Cue::Change(_, _, _))),
                            "{id} track {number}"
                        );
                        changed += 1;
                    }
                    _ => (),
                }
            }
            if let Some(n) = waves.finale {
                assert_eq!(
                    n,
                    if lib.assets.disc().image.game_id() == "GG4J08" {
                        15
                    } else {
                        31
                    }
                );
                assert!(waves.changed(n, 32).is_some());
                bosses += 1;
            }
        }
        eprintln!(
            "Wave cues: {spoken} speeches, {changed} track changes, {bosses} final tracks, peak {peak} compressed voice bytes, mouths {mouths:?}"
        );
        assert_eq!((spoken, changed, bosses, mouths.len()), (145, 21, 4, 14));
        for (speaker, last) in mouths {
            let file = crate::render::screen::scene(lib, &format!("face{speaker:02x}02_mdl.arc"))?;
            assert!(file.surface_of(0).is_some());
            let length = file.pieces[0].animations[0].length;
            assert!(
                length >= last as f32,
                "Speaker {speaker}: {length} vs mouth {last}"
            );
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn first_mission_wave_plays_and_retracts_the_portrait() -> Result<()> {
        let game = game()?;
        let lib = &game.library;
        let mut selection = game.defaults();
        selection.mission = Some(0);
        let mut scene = game.start(selection, 284857219)?;
        let mut audio = Prepared::load(lib, None)
            .mission(lib, &lib.missions[&game.missions[0]].battle)
            .start(lib);
        let opening = &audio.waves.as_ref().unwrap().clips[&"commander_00".parse()?][&1];
        let first_key = if lib.assets.disc().image.game_id() == "GG4J08" {
            0.287
        } else {
            0.104
        };
        assert_eq!(opening.mouth[0].time, first_key);
        let mut frames = [[0.; 2]; 800];
        let mut audible = false;
        let mut first = None;
        let mut poses = std::collections::BTreeSet::new();
        for tick in 1..=900 {
            scene.tick(UnitCommand::default())?;
            // Render only the scripted lines so that hits and weapon effects
            // cannot make a missing voice pass the sound check.
            audio.follow_waves(&scene.battle);
            audio.render_samples(&mut frames);
            audible |= frames.as_flattened().iter().any(|v| v.abs() > 0.001);
            if let Some(face) = audio.faces()[0] {
                let onset = *first.get_or_insert(tick);
                assert_eq!(face.speaker, 0);
                if tick - onset < 4 {
                    assert_eq!(face.height, tick - onset + 1);
                }
                poses.insert(face.picture);
            } else if first.is_some() {
                break;
            }
        }
        assert!(audible && first.is_some());
        assert!(poses.len() >= 2);
        assert!(audio.faces().iter().all(Option::is_none));
        Ok(())
    }
}
