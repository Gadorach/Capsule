//! The desktop multiplayer battle screen running over a Vita match. The
//! transport owns the input clock; no disc access or message arrival can
//! cause a screen tick by itself.
use crate::diagnostics::micros;
use crate::game::{Game, Match};
use anyhow::{Context, Result, ensure};
use capsule_content::{
    definition::{DefinitionKind, ScreenDefinition},
    layer::{DefinitionKey, Layer},
};
use capsule_model::scene::ScreenPart;
use capsule_screen::{
    battle::{
        BattleShot,
        report::{BattleReport, ReportRequest, SeenSeat},
    },
    input::{ScreenButton, ScreenButtons, ScreenInput, ScreenPorts},
    player::{ScreenClock, ScreenOpening, ScreenPlayer, ScreenRequest},
    shelf::SceneShelf,
};
use capsule_simulation::{
    angle::Heading,
    camera::{CameraRig, FollowCamera},
    input::{UnitCommand, WrittenTick},
    script::SessionDigest,
    unit::UnitId,
};
use glam::Vec2;
use rhai::{Dynamic, Map};
use std::{num::NonZeroUsize, sync::Arc};

pub mod local;
pub mod resume;
mod voices;
#[cfg(any(vita_debugger, feature = "preview"))]
pub(crate) use voices::Playback;

const SCREEN: &str = "online_battle";
pub const SEED: u64 = 284_857_219;
pub const TICKS: u32 = 600;

// The renderer draws the HUD from Frame, never from the Rhai board.
// Keep the desktop's lead, banner, pause, results and every component
// that can issue speech or sound. In particular both seats' threat and
// ammunition state must advance in their original order, even off screen.
fn native_panel(shelf: &SceneShelf, opening: &mut ScreenOpening) -> Result<bool> {
    if opening.screen.as_str() != SCREEN
        || !opening.edited.shared.is_empty()
        || !opening.edited.screens.is_empty()
    {
        return Ok(false);
    }
    let library = shelf.library();
    // Only specialise the single-screen Vita shelf assembled below.
    // A full content library (including the desktop comparison) keeps
    // the complete board.
    if library.screens.len() != 1 {
        return Ok(false);
    }
    macro_rules! stock {
        ($($name:literal),+) => {
            $(if library.scripts.get(&$name.parse()?).is_none_or(|s|
                s.script.trim() != include_str!(concat!("../../../content/definitions/scripts/", $name, ".rhai")).trim()
            ) {return Ok(false);})+
        }
    }
    stock!(
        "battle_panel",
        "battle_lead",
        "battle_reticle",
        "battle_gauges",
        "battle_timer",
        "battle_boost",
        "battle_health",
        "battle_weapons",
        "battle_combo",
        "battle_plate",
        "battle_reserve",
        "battle_threats",
        "battle_slide"
    );
    let id = "battle_panel".parse()?;
    let panel = &library.scripts[&id].script;
    let Some((before, rest)) = panel.split_once("fn panel_add(screen, name, settings, scene, seat) {") else {
        return Ok(false);
    };
    let Some((middle, rest)) = rest.split_once("for position in 0..this.reticles.len() {") else {
        return Ok(false);
    };
    let Some((_, after)) = rest.split_once("if !is_seen {") else {
        return Ok(false);
    };
    let script = format!(
        r#"{before}fn panel_add(screen, name, settings, scene, seat) {{
        if !(name in ["threats", "alert", "burst"]) {{ return; }}
        {middle}if !is_seen {{{after}"#
    );
    Arc::make_mut(&mut opening.edited).shared.insert(id, script);
    Ok(true)
}

pub fn plan(game: &Game) -> Result<(capsule_content::definition::battle::BattlePlan, u64)> {
    // Most borgs cannot speak without a commander. Exercise speech and
    // cross-edition recording lengths as well as the battle itself.
    let find = |name: &str| {
        game.roster
            .iter()
            .position(|id| id.as_str() == name)
            .with_context(|| format!("Missing room fighter {name}"))
    };
    let mut choice = game.defaults();
    choice.player = find("pl0629")?;
    choice.enemy = find("pl062a")?;
    // The online battle screen draws music itself, as on desktop.
    let mut plan = game.plan(choice);
    for (port, team) in plan.teams.iter_mut().enumerate() {
        team.commanders[0].is_player = true;
        team.commanders[0].port = Some(port);
    }
    let mut rng = fastrand::Rng::with_seed(SEED);
    let deployment = capsule_simulation::battle::draw_forces(&mut plan, &game.library.groups, &mut rng);
    Ok((plan, deployment))
}

/// A v3 cache has the shared scripts and free tables. Reconstruct just the
/// layer the battle overlay reads, using the same inheritance as desktop.
pub fn shelf(
    game: &mut Game,
    bake: impl FnOnce(&mut capsule_model::scene::SceneFile) -> Result<()>,
) -> Result<SceneShelf> {
    let key = DefinitionKey {
        kind: DefinitionKind::Screen,
        id: SCREEN.parse()?,
    };
    if !game.library.screens.contains_key(&key.id) {
        let lib = Arc::get_mut(&mut game.library).context("Battle library still in use")?;
        let mut layer = Layer::new("battle".into());
        for (name, source, script) in [
            (
                "versus_battle",
                include_str!("../../../content/definitions/screens/versus_battle.toml"),
                include_str!("../../../content/definitions/screens/versus_battle.rhai"),
            ),
            (
                SCREEN,
                include_str!("../../../content/multiplayer/content/screens/online_battle.toml"),
                include_str!("../../../content/multiplayer/content/screens/online_battle.rhai"),
            ),
        ] {
            let mut table: toml::Table = toml::from_str(source)?;
            table.insert("script".into(), script.into());
            layer.definitions.insert(
                DefinitionKey {
                    kind: DefinitionKind::Screen,
                    id: name.parse()?,
                },
                table,
            );
        }
        for (id, table) in &lib.free_tables {
            if id.as_str().starts_with("battle_") || id.as_str().starts_with("score_") {
                let mut values = table.values.clone();
                if !table.rows.is_empty() {
                    values.insert(
                        "rows".into(),
                        toml::Value::Array(table.rows.iter().cloned().map(toml::Value::Table).collect()),
                    );
                }
                layer.definitions.insert(
                    DefinitionKey {
                        kind: DefinitionKind::Table,
                        id: id.clone(),
                    },
                    values,
                );
            }
        }
        let mut tables = capsule_content::layer::LayerStack::default();
        tables.push(layer)?;
        let definition: ScreenDefinition =
            toml::Value::Table(tables.definitions()[&key].table.clone()).try_into()?;
        lib.tables = tables;
        lib.screens.insert(key.id, definition);
    }
    // The 18 MB single-view panel exceeds the shelf budget. An uncached
    // scene would leave a separate decoded copy in every script actor.
    crate::game::check_memory()?;
    let definition = &game.library.screens[&SCREEN.parse()?];
    let asset = definition
        .scenes
        .get("panel_one")
        .context("Missing single-view panel")?;
    let mut panel = game.library.model(asset)?;
    bake(&mut panel)?;
    let shelf = SceneShelf::keeping(game.library.clone(), NonZeroUsize::new(8 << 20).unwrap());
    shelf.keep_animation(asset.clone(), panel);
    Ok(shelf)
}

/// The cache normally keeps neither the editor layers nor screen scenes.
#[cfg(any(vita_debugger, feature = "preview"))]
pub fn release(game: &mut Game) {
    if let Some(lib) = Arc::get_mut(&mut game.library) {
        lib.screens.retain(|id, _| id.as_str() != SCREEN);
        lib.tables = Default::default();
    }
}

pub struct Duel {
    pub scene: Match,
    screen: ScreenPlayer,
    clock: ScreenClock,
    seed: u64,
    arguments: Map,
    views: Views,
    voices: voices::Timeline,
    pub advances: u32,
    pub pauses: u32,
    pub speaking: u32,
    pub hears: bool,
    /// Microseconds used for simulation, screen updates and voice decisions.
    pub times: [u64; 3],
}

// The threat indicators consult every camera, including the remote view,
// and can request speech. Those requests consume voice RNG on both peers.
struct Views {
    rig: CameraRig,
    cameras: [FollowCamera; 2],
    units: [UnitId; 2],
    shown: [UnitId; 2],
    local: usize,
}

impl Views {
    fn new(scene: &Match, local: usize) -> Result<Self> {
        let units: Vec<_> = scene
            .battle
            .units()
            .filter_map(|(id, u)| u.spawn().mind.is_none().then_some(id))
            .collect();
        let units: [UnitId; 2] = units.try_into().ok().context("Expected two player seats")?;
        ensure!(local < units.len(), "Missing local player");
        let definition = toml::from_str(include_str!("../../../content/definitions/cameras/follow.toml"))?;
        let rig = CameraRig::new(definition, Default::default(), 1);
        let cameras = units.map(|unit| rig.behind(scene.battle.unit(unit).unwrap()));
        Ok(Self {
            rig,
            cameras,
            units,
            shown: units,
            local,
        })
    }
    fn follow(&mut self, scene: &mut Match) {
        let battle = &scene.battle;
        let remaining = self.units.into_iter().find(|&unit| !battle.is_out(unit));
        for (i, &unit) in self.units.iter().enumerate() {
            let shown = remaining.filter(|_| battle.is_out(unit)).unwrap_or(unit);
            self.rig.track(&mut self.cameras[i], battle, self.shown[i], shown);
            self.shown[i] = shown;
        }
        self.show_local(scene);
    }
    fn show_local(&self, scene: &mut Match) {
        let camera = &self.cameras[self.local];
        scene.local_player = Some(self.units[self.local]);
        scene.view = camera.heading();
        scene.camera.eye = camera.eye();
        scene.camera.focus = camera.focus();
    }
    fn report(&self, scene: &Match, ran: bool) -> Result<Dynamic> {
        let seats = self
            .units
            .into_iter()
            .enumerate()
            .map(|(port, unit)| {
                let here = port == self.local;
                let camera = &self.cameras[port];
                SeenSeat {
                    unit,
                    shown: self.shown[port],
                    is_player: true,
                    port: Some(port),
                    position: port,
                    view: camera.heading().degrees(),
                    look: here.then_some((camera.eye(), camera.focus())),
                    part: ScreenPart::WHOLE,
                    place: here.then_some(0),
                    field_of_view: self.rig.definition.field_of_view,
                    is_watching: false,
                }
            })
            .collect();
        let report = BattleReport::new(&ReportRequest {
            battle: &scene.battle,
            seats,
            has_run: ran,
        });
        rhai::serde::to_dynamic(report).map_err(|e| anyhow::anyhow!("Battle report: {e}"))
    }
}

impl Duel {
    #[cfg(feature = "server-test")]
    pub fn agree_voices(&mut self, lengths: capsule_content::library::VoiceLengths) -> Result<()> {
        ensure!(self.ticks() == 0, "Battle already started");
        self.voices.agreed = lengths;
        Ok(())
    }

    pub fn open(shelf: &SceneShelf, scene: Match, local: usize, seed: u64, arguments: Map) -> Result<Self> {
        let mut opening = ScreenOpening::new(SCREEN.parse()?, seed);
        opening.arguments = arguments;
        Self::from_opening(
            shelf,
            scene,
            local,
            opening,
            Default::default(),
            capsule_session::SoundsPast {
                chance: seed,
                ..Default::default()
            },
        )
    }

    fn from_opening(
        shelf: &SceneShelf,
        mut scene: Match,
        local: usize,
        mut opening: ScreenOpening,
        lengths: capsule_content::library::VoiceLengths,
        sounds: capsule_session::SoundsPast,
    ) -> Result<Self> {
        let views = Views::new(&scene, local)?;
        views.show_local(&mut scene);
        let seed = opening.seed;
        let arguments = opening.arguments.clone();
        opening.battle = views.report(&scene, false)?;
        let clock = opening.clock.clone();
        let native = native_panel(shelf, &mut opening)?;
        checkpoint!("Room: native HUD only={native}");
        let screen = ScreenPlayer::open(shelf, opening)?;
        let voices = voices::Timeline::new(shelf.library(), &scene.battle, lengths, sounds);
        Ok(Self {
            scene,
            screen,
            clock,
            seed,
            arguments,
            views,
            voices,
            advances: 0,
            pauses: 0,
            speaking: 0,
            hears: false,
            times: [0; 3],
        })
    }

    pub fn ticks(&self) -> u32 {
        self.clock.ticks()
    }

    #[cfg(any(vita_debugger, feature = "preview"))]
    pub fn local_input(&self, mut command: UnitCommand, buttons: ScreenButtons) -> WrittenTick {
        let camera = &self.views.cameras[self.views.local];
        command.view = camera.heading();
        command.keeps_target = camera.is_turning();
        WrittenTick::new(command, buttons.bits())
    }

    /// The script has already chosen a track when it opens. Read it once
    /// during loading, without consuming an extra draw or advancing time.
    #[cfg(any(vita_debugger, feature = "preview"))]
    pub fn music(&self) -> Option<u32> {
        use capsule_content::definition::audio::SoundName;
        use capsule_screen::board::SoundOrder;
        self.screen.read_board(|board| {
            board.sounds.iter().rev().find_map(|order| match order {
                SoundOrder::Music(SoundName::Number(n)) => u32::try_from(*n).ok(),
                _ => None,
            })
        })
    }

    #[cfg(any(vita_debugger, feature = "preview"))]
    pub fn playback(&mut self) -> impl Iterator<Item = Playback> + '_ {
        self.voices.playback.drain(..)
    }

    // Read the actual pause script. A stopped simulation can also mean the
    // opening or final camera, so a frozen battle alone isn't a pause.
    pub fn pause(&self) -> Option<(u32, usize, usize)> {
        let memory = self.screen.memory().read_lock::<Map>()?;
        let lead = memory.get("lead")?.read_lock::<Map>()?;
        let menu = lead.get("pause")?.read_lock::<Map>()?;
        if !menu.get("is_open")?.as_bool().ok()? {
            return None;
        }
        let tick = menu.get("tick")?.as_int().ok()?.try_into().ok()?;
        let port = menu.get("port")?.as_int().ok()?.try_into().ok()?;
        let row = menu.get("choice")?.as_int().ok()?.try_into().ok()?;
        Some((tick, port, row))
    }

    pub fn digest(&self) -> u64 {
        SessionDigest::running(
            self.seed,
            self.ticks(),
            [(self.screen.id().as_str(), &self.arguments)],
            Some((self.screen.luck(), self.screen.voices())),
            Some(self.scene.battle.digest()),
        )
    }

    pub fn advance(&mut self, inputs: [WrittenTick; 2]) -> Result<Option<ScreenRequest>> {
        let start = micros();
        let direction = self.screen.battle_direction();
        let battle = &mut self.scene.battle;
        if direction.shot == BattleShot::Units {
            battle.celebrate();
        }
        if direction.runs {
            if direction.forgets_presses {
                battle.forget_presses();
            }
            battle.set_played(direction.is_played);
            let commands = inputs.each_ref().map(WrittenTick::command);
            self.scene.advance_units(|id| {
                self.views
                    .units
                    .iter()
                    .position(|&unit| id == unit)
                    .map(|port| commands[port])
                    .unwrap_or_default()
            })?;
            self.advances += 1;
            self.views.follow(&mut self.scene);
        } else {
            self.pauses += 1;
        }
        let simulated = micros();
        self.screen
            .tell_battle(self.views.report(&self.scene, direction.runs)?);
        let ports = ScreenPorts::new(inputs.iter().map(|input| {
            Some(ScreenInput::with_stick(
                ScreenButtons::from_bits(input.buttons),
                input.command().stick,
            ))
        }));
        let request = self.screen.advance(ports)?;
        let _ = self.screen.take_rumbles();
        let updated = micros();
        self.hears = direction.runs && direction.is_heard;
        let voices = self
            .voices
            .advance(&self.scene.battle, self.hears, self.screen.take_sounds())?;
        self.scene.battle.set_spoken(voices.iter().any(|v| v.shows_face));
        self.speaking += u32::from(!voices.is_empty());
        self.screen
            .tell_voices(rhai::serde::to_dynamic(voices).map_err(|e| anyhow::anyhow!("Voices: {e}"))?);
        self.times = [simulated - start, updated - simulated, micros() - updated];
        Ok(request)
    }
}

/// Same local diagnostic on the handheld and in the loss/reordering test.
pub fn input(port: usize, tick: u32) -> WrittenTick {
    let command = UnitCommand {
        stick: Vec2::new(if port == 0 { 0.25 } else { -0.25 }, 0.45),
        view: Heading::from_degrees(if port == 0 { 15. } else { -155. }),
        attack: tick % 37 < 6,
        jump: tick % 95 < 12,
        special: port == 1 && tick % 113 < 7,
        ..Default::default()
    };
    let buttons = match (port, tick) {
        (1, 240 | 285) => ScreenButtons::from_iter([ScreenButton::Start]),
        (1, 275) => ScreenButtons::from_iter([ScreenButton::Down]),
        _ => ScreenButtons::default(),
    };
    WrittenTick::new(command, buttons.bits())
}

pub fn arguments() -> Result<Map> {
    let table: toml::Table = toml::from_str(
        r#"
        [setup]
        players = [{name = "Kou"}, {name = "Mana"}]
        battles = 1
        rounds = 3
        wins = [0, 0]
    "#,
    )?;
    Ok(rhai::serde::to_dynamic(table)
        .map_err(|e| anyhow::anyhow!("Room arguments: {e}"))?
        .cast())
}

#[cfg(not(target_os = "vita"))]
pub fn check(mut game: Game, join: bool) -> Result<()> {
    let shelf = shelf(&mut game, |_| Ok(()))?;
    let (plan, deployment) = plan(&game)?;
    let scene = game.deploy(plan.clone(), deployment, true)?;
    let mut pair = local::Pair::new(&game)?;
    let mut duel = if join {
        pair.join(&shelf, scene, &plan)?
    } else {
        Duel::open(&shelf, scene, 0, SEED, arguments()?)?
    };
    for tick in 1..=TICKS {
        if join && tick <= local::JOIN_TICK {
            ensure!(pair.catch_up(&mut duel)?, "Missing history at {tick}");
            if tick == local::JOIN_TICK {
                ensure!(!pair.catch_up(&mut duel)?, "Excess history");
            }
        } else {
            let [input, _] = pair.next(tick)?;
            ensure!(duel.advance(input)?.is_none(), "Unexpected transition at {tick}");
        }
        if duel.times.iter().sum::<u64>() > 16_666 {
            checkpoint!("tick={tick} us [battle, screen, voices]={:?}", duel.times);
        }
        if tick == 280 {
            ensure!(duel.pause() == Some((38, 1, 1)), "Missing second player's pause");
        }
        if tick % 120 == 0 {
            println!(
                "tick={tick} session={:016x} battle={:016x}",
                duel.digest(),
                duel.scene.battle.digest()
            );
        }
    }
    ensure!(
        duel.ticks() == TICKS && duel.pauses == 45 && duel.advances == TICKS - 45,
        "Unexpected room clock"
    );
    println!(
        "{} screen ticks, {} advances, {} paused, {} speaking",
        duel.ticks(),
        duel.advances,
        duel.pauses,
        duel.speaking
    );
    Ok(())
}
