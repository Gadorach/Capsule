use super::*;
use crate::{
    audio::{Audio, Prepared},
    render::screen::{ASPECT, Figure, FigureData, FigureUpload},
};
use glam::{
    Affine3A, Mat4, Vec3,
    camera::rh::{proj::opengl, view},
};
use std::sync::mpsc;
mod challenge;
mod collection;
mod credits;
mod force_battle;
mod garage;
mod keyboard;
mod online;
mod options;
mod story;
mod trade;
mod versus_room;
use story::choice::{Alternative, Next};
mod fade;
use fade::{Destination, Fade};

// menu_words.rhai and pieces.rhai: an opening squash followed by a
// smaller 64-tick pulse. The phase belongs to the arriving page.
fn word_beat(age: u32) -> Affine3A {
    let wave = (std::f32::consts::TAU * (age % 64) as f32 / 64.).cos();
    let (x, y) = if age < 16 { (9., -1.) } else { (0.15, -0.15) };
    Affine3A::from_scale(Vec3::new(1. + x * wave, 1. + y * wave, 1.))
}

// The 3D menu's colour 30 matches colour 2 in the imported message
// palette. Message colour 30 is a different green/red pair.
const FORCE_NAME_INK: usize = 2;

impl Ui {
    fn pad_symbol(&mut self, x: f32, y: f32, key: u32, size: f32) {
        let ink = match key {
            CROSS => 2,
            CIRCLE => 3,
            TRIANGLE => 4,
            SQUARE => 5,
            _ => return,
        };
        self.button_cap(x, y, ink, size);
    }

    // Use the disc's backing plate where one exists. Extra Vita shortcuts
    // share its round shape, with room for longer Start/Select labels.
    fn prompt(&mut self, x: f32, y: f32, key: u32, word: &str) {
        let label = match key {
            START => "START",
            SELECT => "SELECT",
            L => "L",
            R => "R",
            _ => "",
        };
        let half = if label.len() > 1 { 28. } else { 17. };
        self.rounded([x - half, y - 17., half * 2., 34.], 17., [84, 66, 146, 255]);
        if label.is_empty() {
            self.pad_symbol(x, y, key, 26.);
        } else {
            self.centred(x, y - 10., 18., label, WHITE);
        }
        self.menu_word(x + half + 3., y, word);
    }

    fn menu_word(&mut self, x: f32, y: f32, word: &str) {
        for (dx, dy) in [(-1.5, 0.), (1.5, 0.), (0., -1.5), (0., 1.5)] {
            self.text(x + dx, y - 13. + dy, 23., word, [8, 48, 117, 255]);
        }
        self.text(x, y - 13., 23., word, WHITE);
    }
}

fn preview_capture() -> bool {
    #[cfg(target_os = "vita")]
    return false;
    #[cfg(not(target_os = "vita"))]
    std::env::var_os("CAPSULE_CAPTURE").is_some()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Story,
    Replay,
    Challenge,
    Versus,
    Force,
    Trade,
    Options,
    Collection,
    Online,
    Quit,
}
impl Page {
    fn destination(self) -> Option<Destination> {
        match self {
            Self::Story => Some(Destination::Story),
            Self::Challenge => Some(Destination::Challenge),
            Self::Versus => Some(Destination::Versus),
            Self::Force => Some(Destination::Editor),
            Self::Collection => Some(Destination::Collection),
            _ => None,
        }
    }
}
const GEARS: [Page; desk::ONLINE + 1] = [
    Page::Story,
    Page::Challenge,
    Page::Versus,
    Page::Force,
    Page::Trade,
    Page::Options,
    Page::Collection,
    Page::Online,
];

pub(super) struct Menu {
    #[cfg(any(vita_debugger, feature = "preview"))]
    pub room_check: Option<room_check::Mode>,
    pub demo: Option<demo::Mode>,
    pub story: Option<story::Session>,
    player: usize,
    quick_force: Option<usize>,
    pub(super) force_battle: Option<force_battle::Battle>,
    pub choice: Selection,
    pub options: options::Options,
    tv_page: options::Panel,
    pub won: bool,
    pub cleared: bool,
    selected: usize,
    page: Option<Page>,
    row: usize,
    mission: usize,
    course: usize,
    pub(super) course_force: Option<(String, Vec<capsule_content::definition::battle::SquadMember>)>,
    #[cfg(vita_debugger)]
    pub(super) remote: crate::remote::Remote,
}

pub(super) type PreparedMenu = (desk::Desk, Prepared);
pub(super) fn prepare(lib: &capsule_content::library::ContentLibrary) -> Result<PreparedMenu> {
    Ok((desk::Desk::prepare(lib)?, Prepared::menu(lib)))
}

// Force selection and editing use separate scenes for the board and the
// borg pictures. Decode the pictures while the display builds the board.
// Edited archives can expand well beyond the stock scenes' memory use.
fn with_miniatures<T>(
    game: &Game,
    board: &str,
    mut needed: std::collections::BTreeSet<usize>,
    previous: Option<crate::render::screen::Pieces>,
    load_board: impl FnOnce() -> Result<T>,
) -> Result<(T, crate::render::screen::Pieces)> {
    use crate::render::screen::Pieces;
    use capsule_content::asset::AssetReference;

    let lib = &game.library;
    let stock =
        |name: &str| crate::game::stock_model(lib, &AssetReference::whole(name.to_owned().try_into()?));
    #[cfg(target_os = "vita")]
    let room = crate::diagnostics::heap_mb() >= 96;
    #[cfg(not(target_os = "vita"))]
    let room = true;
    let overlap = room && stock(board)? && stock("unitall_mdl.arc")?;
    let previous = previous.filter(|_| overlap);
    if let Some(icons) = &previous {
        let all = needed.len();
        needed.retain(|&id| !icons.has_miniature(id));
        checkpoint!(
            "Menu miniatures: reused {} of {all} for {board}",
            all - needed.len()
        );
        if needed.is_empty() {
            return Ok((load_board()?, previous.unwrap()));
        }
    }
    std::thread::scope(|scope| {
        let worker = overlap
            .then(|| {
                std::thread::Builder::new()
                    .stack_size(2 << 20)
                    .spawn_scoped(scope, || Pieces::prepare_miniatures(lib, &needed))
            })
            .and_then(Result::ok);
        let board = load_board();
        let pictures = worker.map(|job| job.join());
        let board = board?;
        let mut icons = match pictures {
            Some(result) => result.map_err(|_| anyhow::anyhow!("Miniature loader failed"))??,
            None => Pieces::prepare_miniatures(lib, &needed)?,
        };
        icons.upload();
        if let Some(mut previous) = previous {
            previous.add_miniatures(icons);
            return Ok((board, previous));
        }
        Ok((board, icons))
    })
}

impl Menu {
    pub fn new(game: &Game) -> Self {
        Self {
            #[cfg(any(vita_debugger, feature = "preview"))]
            room_check: None,
            demo: None,
            story: None,
            player: 0,
            quick_force: None,
            force_battle: None,
            choice: game.defaults(),
            options: options::Options::load(),
            tv_page: options::Panel::default(),
            won: false,
            cleared: false,
            selected: 0,
            page: None,
            row: 0,
            mission: 0,
            course: 0,
            course_force: None,
            #[cfg(vita_debugger)]
            remote: Default::default(),
        }
    }

    pub fn choose(
        &mut self,
        game: &Game,
        pad: &mut Pad,
        ui: &mut Ui,
        opening: bool,
        prepared: Option<PreparedMenu>,
    ) -> Result<bool> {
        // Story returns straight from results to its awards and map. The
        // title desk (including its actors, menu tracks and preview loader)
        // isn't needed unless the player actually leaves the campaign.
        if !opening
            && prepared.is_none()
            && self.demo.is_none()
            && let Some(leave) = self.resume_story(game, pad, ui)
        {
            return Ok(leave);
        }
        let prepared = match prepared {
            Some(data) => data,
            None => prepare(&game.library)?,
        };
        std::thread::scope(|scope| {
            let (send, requests) = mpsc::channel();
            let (results, receive) = mpsc::sync_channel(1);
            let worker = std::thread::Builder::new()
                .stack_size(4 * 1024 * 1024)
                .spawn_scoped(scope, move || load_previews(game, requests, results));
            if let Err(e) = worker {
                checkpoint!("Model previews disabled: {e}");
            }
            let preview = Preview {
                send,
                receive,
                index: None,
                age: 0,
                cache: Vec::new(),
                upload: None,
                stage_panel: None,
                tv: None,
                failed: false,
            };
            let (desk, prepared) = prepared;
            let mut audio = prepared.with_cue(self.options.levels()).start(&game.library);
            audio.enable_voices(scope, &game.library);
            self.navigate(game, pad, ui, opening, preview, (desk, audio))
        })
    }

    fn resume_story(&mut self, game: &Game, pad: &mut Pad, ui: &mut Ui) -> Option<bool> {
        if self.page != Some(Page::Story) {
            return None;
        }
        let session = self.story.as_mut()?;
        self.page = None;
        let action = std::thread::scope(|scope| {
            let mut audio = Prepared::load(&game.library, None)
                .with_cue(self.options.levels())
                .start(&game.library);
            audio.enable_voices(scope, &game.library);
            session.run(game, pad, ui, &mut audio, false)
        });
        self.story_action(action, pad, ui)
    }

    fn story_action(&mut self, result: Result<story::Action>, pad: &mut Pad, ui: &mut Ui) -> Option<bool> {
        match result {
            Ok(story::Action::Fight(index)) => {
                self.choice.mission = Some(index);
                self.choice.challenge = None;
                self.page = Some(Page::Story);
                return Some(true);
            }
            Ok(story::Action::Replay) => self.page = Some(Page::Replay),
            Ok(story::Action::Opening) => {
                self.selected = 0;
                self.demo = Some(demo::Mode::Opening);
            }
            Ok(story::Action::Quit) => return Some(false),
            Ok(story::Action::Back) => {}
            Err(e) => report(&e, pad, ui),
        }
        None
    }

    fn navigate(
        &mut self,
        game: &Game,
        pad: &mut Pad,
        ui: &mut Ui,
        opening: bool,
        mut preview: Preview,
        (mut desk, mut audio): (desk::Desk, Audio<'_>),
    ) -> Result<bool> {
        desk.upload();
        let after_demo = self.demo.take();
        let opening = opening || after_demo == Some(demo::Mode::Opening);
        if after_demo == Some(demo::Mode::Opening) {
            if !desk.opening_without_logos(game, ui, pad, &mut audio)? {
                return Ok(false);
            }
        } else if opening {
            if !desk.opening(game, ui, pad, &mut audio)? {
                return Ok(false);
            }
        } else if self.page != Some(Page::Online) {
            audio.music(
                &game.library,
                if self.force_battle.is_some() { 21 } else { 29 },
                1.,
            );
        }
        let mut camera: f32 = if opening { 400. } else { 449. };
        let mut speed = 0f32;
        let mut repeat = Repeat::default();
        let mut age = 0u32;
        let mut idle = 0u32;
        let mut quick =
            self.page == Some(Page::Versus) && self.force_battle.as_ref().is_none_or(|b| b.seats.is_none());
        #[cfg(vita_debugger)]
        if opening && crate::remote::editor_sample() {
            garage::sample_full_box(game, pad, ui)?;
            pad.consume_held();
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("full_editor") {
            garage::sample_full_box(game, pad, ui)?;
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("roster") {
            super::versus::roster_preview(game, ui)?;
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("selector_motion") {
            story::choice::capture_motion(game, ui)?;
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("select_force") {
            story::choice::exercise_match(game, ui, &mut audio)?;
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        let online_test = std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("online");
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if online_test {
            camera = 449.;
            self.exercise_online(game, pad, &mut desk, ui, &mut audio)?;
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("trade") {
            trade::exercise(game, pad, ui, &mut audio)?;
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("players") {
            pad.script = Some([0, DOWN, 0, CROSS, 0, START].into());
            ensure!(
                self.select_player(game, pad, ui, &mut audio) == Some(true) && self.player == 1,
                "File selection"
            );
            ensure!(
                self.story.as_ref().and_then(story::Session::collection).is_some(),
                "No player inventory"
            );
            pad.script = Some([0, CIRCLE].into());
            ensure!(
                self.select_player(game, pad, ui, &mut audio) == Some(false) && self.player == 1,
                "File cancellation"
            );
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        let force_test = std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("force_battle");
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if force_test {
            quick = true;
            camera = 449.;
            self.selected = GEARS.iter().position(|&p| p == Page::Versus).unwrap();
            self.page = Some(Page::Versus);
            self.story = Some(story::Session::open(game)?);
            force_battle::exercise(game, &mut self.story.as_mut().unwrap().campaign, pad)?;
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if let Ok(mode @ ("room" | "room_guest" | "room_join" | "room_join_cancel" | "room_cancel")) =
            std::env::var("CAPSULE_CAPTURE").as_deref()
        {
            if pad.script.is_some() {
                ensure!(
                    self.page.is_none() && GEARS[self.selected] == Page::Versus,
                    "Lost Versus selection"
                );
                ensure!(
                    !game
                        .library
                        .screens
                        .keys()
                        .any(|id| id.as_str() == "online_battle"),
                    "Room still loaded"
                );
                ui.begin();
                desk.show(449., Some(self.selected))?;
                screenshot(ui, "room-return.ppm")?;
                ui.finish();
                checkpoint!("Local room: returned to Versus gear");
                return Ok(false);
            }
            camera = 449.;
            self.selected = GEARS.iter().position(|&p| p == Page::Versus).unwrap();
            let button = match mode {
                "room_guest" => CIRCLE,
                "room_join" | "room_join_cancel" => TRIANGLE,
                _ => CROSS,
            };
            let (ticks, exit) = if mode.ends_with("_cancel") {
                (30, CIRCLE)
            } else {
                (crate::room::TICKS, CROSS)
            };
            pad.script = Some(
                std::iter::once(L | R | button)
                    .chain((0..ticks).map(|_| 0))
                    .chain([exit])
                    .collect(),
            );
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if demo::capturing() {
            if let Some(mode) = after_demo {
                let full = std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("demo");
                ensure!(
                    mode == if full {
                        demo::Mode::Opening
                    } else {
                        demo::Mode::Title
                    },
                    "Demo handoff {mode:?}"
                );
                ensure!(self.story.is_none() && self.page.is_none(), "Demo changed Story");
                ui.begin();
                desk.show(449., Some(self.selected))?;
                screenshot(ui, "demo-return.ppm")?;
                ui.finish();
                checkpoint!("Demo returned through {mode:?}");
                return Ok(false);
            }
            idle = desk.patience() - 1;
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("story_menu") {
            story::start::exercise(game, ui, &mut audio)?;
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("prologue") {
            story::prologue::exercise(game, ui, &mut audio)?;
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("ending") {
            story::exercise_ending(game, ui, &mut audio)?;
            let mut input = Pad {
                script: Some([0; 24].into_iter().chain([START]).collect()),
                ..Default::default()
            };
            ensure!(
                desk.opening_without_logos(game, ui, &mut input, &mut audio)?,
                "Opening after records"
            );
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("film") {
            film::exercise(game, ui, &mut audio)?;
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("records") {
            story::records::exercise(game, ui, &mut audio)?;
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("options") {
            self.story = Some(story::Session::open(game)?);
            let active = self.story.as_ref().unwrap().campaign.stock.active;
            self.quick_force = Some(active);
            for (row, b) in [(0, LEFT), (1, L), (2, LEFT), (3, RIGHT), (4, RIGHT), (6, 0)] {
                self.row = row;
                self.change(game, Page::Options, b, &mut audio);
                ui.begin();
                self.page = Some(Page::Options);
                self.desk_frame(game, &mut desk, 589., &mut preview, ui)?;
                screenshot(ui, &format!("options-{row}.ppm"))?;
                ui.finish();
            }
            ensure!(
                self.options.music == 95
                    && self.options.effects == 99
                    && self.options.voices == 95
                    && self.options.mono
                    && self.options.workers == 3,
                "Option controls"
            );
            for (b, tag) in [
                (CROSS, "more"),
                (DOWN, "staff"),
                (UP, "more-again"),
                (CROSS, "cheats"),
                (LEFT, "picker"),
                (DOWN, "editor"),
                (LEFT, "both"),
                (TRIANGLE, "details"),
                (CIRCLE, "close"),
                (DOWN, "unavailable"),
                (CIRCLE, "return"),
                (CIRCLE, "settings"),
            ] {
                ensure!(self.tv_input(b) == options::TvAction::Handled, "TV input {tag}");
                ui.begin();
                self.desk_frame(game, &mut desk, 589., &mut preview, ui)?;
                screenshot(ui, &format!("options-{tag}.ppm"))?;
                ui.finish();
            }
            ensure!(
                self.tv_page == options::Panel::Settings
                    && self.row == 6
                    && self.options.tools.editor
                    && self.options.tools.picker,
                "More and Cheats return"
            );
            ensure!(
                self.force().unwrap().1 == active && self.force().unwrap().0.active == active,
                "Options changed the active force"
            );
            self.change(game, Page::Options, SELECT, &mut audio);
            ensure!(self.options == options::Options::default(), "Restore defaults");
            self.row = 0;
            self.change(game, Page::Versus, RIGHT, &mut audio);
            let (stock, selected) = self.force().unwrap();
            ensure!(
                selected != active && stock.active == active,
                "Quick choice changed Story"
            );
            options::check_audio(game)?;
            credits::capture(game, &mut desk, ui, &mut audio)?;
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("shield") {
            let mut plan = game.setup(game.defaults(), 42)?;
            plan.teams[0].commanders[0].squad[0].borg = "pl020a".parse()?;
            let mut scene = game.deploy(plan, 42, true)?;
            let mut world = World::spectator(&mut scene, &game.library)?;
            let mut history = Default::default();
            let mut frame = Frame::default();
            for _ in 0..160 {
                scene.tick(UnitCommand::default())?;
                frame.capture(&scene, &mut history);
            }
            let knight = scene
                .battle
                .unit(scene.player().context("Missing Normal Knight")?)
                .unwrap();
            frame.focus = knight.target_point();
            let height = knight.profile().borg.body.height;
            let shield = knight
                .profile()
                .borg
                .parts
                .values()
                .find(|part| part.guard.is_some())
                .context("Missing shield")?;
            ensure!(
                knight.pose().held_parts.contains(&shield.part),
                "Shield is not held"
            );
            world.load_visible(&frame, &game.library)?;
            for i in 0..12 {
                let (x, z) = (i as f32 * std::f32::consts::TAU / 12.).sin_cos();
                frame.eye = frame.focus + Vec3::new(x, 0.13, z) * height * 2.1;
                ui.begin();
                world.draw_view(&frame, false);
                screenshot(ui, &format!("shield-{i}.ppm"))?;
                ui.finish();
            }
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("blade") {
            let seed = 1169261812;
            let mut scene = game.deploy(game.demonstration(seed)?, seed, true)?;
            crate::game::demonstration::Audience::start(&mut scene, seed, 3436, 60)?;
            let mut world = World::spectator(&mut scene, &game.library)?;
            let mut frame = Frame::default();
            let mut history = Default::default();
            for tick in 1..=1000 {
                scene.tick(UnitCommand::default())?;
                frame.capture(&scene, &mut history);
                if tick == 100 {
                    let knight = scene
                        .battle
                        .units()
                        .map(|(_, u)| u)
                        .find(|u| u.profile().id.as_str() == "pl0205")
                        .context("No Dark Knight")?;
                    ensure!(
                        [11, 12].iter().all(|p| knight.pose().held_parts.contains(p)),
                        "Missing blades"
                    );
                }
                if matches!(
                    tick,
                    40 | 70
                        | 100
                        | 105
                        | 110
                        | 120
                        | 130
                        | 140
                        | 150
                        | 180
                        | 220
                        | 310
                        | 390
                        | 515
                        | 725
                        | 1000
                ) {
                    world.load_visible(&frame, &game.library)?;
                    ui.begin();
                    world.draw_view(&frame, false);
                    screenshot(ui, &format!("blade-{tick}.ppm"))?;
                    ui.finish();
                }
            }
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("parts") {
            for i in 0..32 {
                ui.begin();
                desk.show(449., None)?;
                screenshot(ui, &format!("desk-gears-{i}.ppm"))?;
                ui.finish();
            }
            for id in ["pl0f06", "pl0f07"] {
                let mut plan = game.setup(game.defaults(), 42)?;
                plan.teams[0].commanders[0].squad[0].borg = id.parse()?;
                let mut scene = game.deploy(plan, 42, true)?;
                let mut world = World::spectator(&mut scene, &game.library)?;
                let mut history = Default::default();
                let mut frame = Frame::default();
                for tick in 0..=130 {
                    scene.tick(UnitCommand {
                        stick: glam::Vec2::X,
                        ..Default::default()
                    })?;
                    frame.capture(&scene, &mut history);
                    if !matches!(tick, 100 | 130) {
                        continue;
                    }
                    let player = scene
                        .battle
                        .unit(scene.player().context("Missing Death Eye")?)
                        .unwrap();
                    let pose = player.pose();
                    let fighter = frame
                        .units
                        .iter()
                        .find(|u| u.appearance.as_ref() == crate::game::appearance(player))
                        .context("Death Eye snapshot")?;
                    ensure!(fighter.copies == pose.pose.copies(), "Lost attachment poses");
                    ensure!(
                        fighter.copies.len() == 3 && fighter.held.contains(&1),
                        "Death Eye legs"
                    );
                    checkpoint!(
                        "Parts: {id} tick {tick}, held={:?}, copies={:?}",
                        fighter.held,
                        fighter
                            .copies
                            .iter()
                            .map(|c| (c.part, c.copy, c.joints.len()))
                            .collect::<Vec<_>>()
                    );
                    frame.focus = player.target_point();
                    let height = player.profile().borg.body.height;
                    let direction = if tick == 100 {
                        Vec3::new(0.9, 1.7, -3.6)
                    } else {
                        Vec3::new(0., 3.5, -0.25)
                    };
                    frame.eye = frame.focus + direction * height;
                    world.load_visible(&frame, &game.library)?;
                    for old in [false, true] {
                        if old {
                            for fighter in &mut frame.units {
                                fighter.copies.clear();
                            }
                        }
                        ui.begin();
                        world.draw_view(&frame, false);
                        screenshot(ui, &format!("{id}-{tick}-old-{old}.ppm"))?;
                        ui.finish();
                    }
                }
            }
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("reserves") {
            super::reserve_preview(game, ui)?;
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("chrono") {
            super::chrono_preview(game, ui)?;
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("garage_motion") {
            garage::capture_motion(game, ui)?;
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("garage") {
            garage::capture(game, ui, &mut audio)?;
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("collection") {
            collection::capture(game, ui, &mut preview, &mut audio)?;
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("full_stock") {
            story::start::full::exercise(game, ui, &mut audio)?;
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("rewards") {
            story::rewards::capture(game, ui)?;
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("story") {
            story::capture_pages(game, ui)?;
            story::exercise(game, ui, &mut audio)?;
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("replay") {
            if !desk.opening(game, ui, pad, &mut audio)? {
                return Ok(false);
            }
            // Simulate a fast scroll, then settle on one borg and return
            // to it after previewing another. GL stays on this thread.
            for tick in 0..120 {
                self.choice.player = (tick / 8) % game.roster.len();
                ui.begin();
                desk.show(449., None)?;
                self.draw(game, Page::Versus, &mut preview, ui)?;
                ui.finish();
            }
            for i in [0, 1, 0] {
                self.choice.player = i;
                for tick in 0..600 {
                    ui.begin();
                    desk.show(449., None)?;
                    self.draw(game, Page::Versus, &mut preview, ui)?;
                    ui.finish();
                    if preview.ready() {
                        ensure!(!preview.failed, "Preview failed");
                        checkpoint!("Preview {i} ready after {tick} frames");
                        break;
                    }
                }
                ensure!(preview.ready(), "Preview did not settle");
            }
            return Ok(false);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("pages") {
            for (i, page) in GEARS.into_iter().enumerate() {
                ui.begin();
                desk.show(449., Some(i))?;
                screenshot(ui, &format!("gear-{i}.ppm"))?;
                ui.finish();
                if page == Page::Online {
                    ui.begin();
                    online::Board::new()?.draw(ui, 0);
                    screenshot(ui, "page-7.ppm")?;
                    ui.finish();
                    continue;
                }
                if page == Page::Force {
                    garage::capture_page(game, ui, "page-3")?;
                    continue;
                }
                if page == Page::Collection {
                    collection::capture_page(game, ui)?;
                    continue;
                }
                if page == Page::Trade {
                    trade::capture_page(game, ui)?;
                    continue;
                }
                if page == Page::Options {
                    self.page = Some(page);
                    ui.begin();
                    self.desk_frame(game, &mut desk, 589., &mut preview, ui)?;
                    screenshot(ui, &format!("page-{i}.ppm"))?;
                    ui.finish();
                    self.page = None;
                    continue;
                }
                let page = if page == Page::Story { Page::Replay } else { page };
                for tick in 0..600 {
                    ui.begin();
                    desk.show(if page == Page::Options { 589. } else { 449. }, None)?;
                    self.draw(game, page, &mut preview, ui)?;
                    if tick >= 11 && (preview.ready() || page == Page::Options) {
                        screenshot(ui, &format!("page-{i}.ppm"))?;
                        ui.finish();
                        break;
                    }
                    ui.finish();
                }
            }
            return Ok(false);
        }
        checkpoint!(
            "Desk ready: {} fighters, {} stages, {} missions",
            game.roster.len(),
            game.stages.len(),
            game.missions.len()
        );
        let mut arrival = (!opening && self.page != Some(Page::Online)).then_some(Fade::Black(32));
        self.course_force = None;
        loop {
            if self.page == Some(Page::Versus) && !quick && camera == 449. {
                preview.release();
                let shade = arrival.take().unwrap_or(Fade::Black(30));
                match versus_room::run(self, game, pad, ui, &mut audio, shade) {
                    Ok(versus_room::Exit::Quit) => return Ok(false),
                    Ok(versus_room::Exit::Quick) => {
                        quick = true;
                        arrival = Some(Fade::Black(30));
                        repeat = Repeat::default();
                        continue;
                    }
                    Ok(versus_room::Exit::Play(battle)) => {
                        self.force_battle = Some(*battle);
                        self.choice.mission = None;
                        self.choice.challenge = None;
                        self.cleared = false;
                        checkpoint!("Battle setup accepted: Versus, selector=true");
                        audio.fade();
                        audio.sound(124);
                        return Ok(true);
                    }
                    Ok(versus_room::Exit::Back) => (),
                    Err(e) if preview_capture() => return Err(e),
                    Err(e) => report(&e, pad, ui),
                }
                self.page = None;
                self.force_battle = None;
                arrival = Some(Fade::Black(32));
                audio.music(&game.library, 29, 1.);
                idle = 0;
                repeat = Repeat::default();
                continue;
            }
            if self.page == Some(Page::Challenge) && camera == 449. {
                preview.release();
                let shade = arrival.take().unwrap_or(Fade::Black(30));
                match challenge::run(self, game, pad, ui, &mut audio, shade) {
                    Ok(Next::Quit) => return Ok(false),
                    Ok(Next::Fight(_)) => {
                        self.choice.mission = None;
                        self.choice.challenge = Some((self.course, 0));
                        self.cleared = false;
                        checkpoint!(
                            "Battle setup accepted: Challenge, selector={}",
                            self.course_force.is_some()
                        );
                        audio.fade();
                        audio.sound(124);
                        return Ok(true);
                    }
                    Ok(Next::Back) => (),
                    Err(e) if preview_capture() => return Err(e),
                    Err(e) => report(&e, pad, ui),
                }
                self.page = None;
                arrival = Some(Fade::Black(32));
                audio.music(&game.library, 29, 1.);
                idle = 0;
                repeat = Repeat::default();
                continue;
            }
            if let Some(fade) = arrival.take() {
                let zoom_in = self.page == Some(Page::Options) && camera == 449.;
                let zoom_out = self.page.is_none() && camera == 589.;
                fade.enter(ui, |ui, _| {
                    if zoom_in {
                        camera = (camera.max(549.) + 1.).min(589.);
                    } else if zoom_out {
                        camera -= 1.;
                    }
                    self.desk_frame(game, &mut desk, camera, &mut preview, ui)
                })?;
            }
            if self.page == Some(Page::Online) && camera == 449. {
                preview.hide();
                audio.music(&game.library, 21, 1.);
                match online::run(pad, ui, &mut audio, &mut self.row)? {
                    online::Action::Quit => return Ok(false),
                    online::Action::Back => {
                        self.page = None;
                        arrival = Some(Fade::Black(32));
                        audio.music(&game.library, 29, 1.);
                        idle = 0;
                        repeat = Repeat::default();
                        continue;
                    }
                    #[cfg(any(vita_debugger, feature = "preview"))]
                    online::Action::Check(mode) => {
                        self.room_check = Some(mode);
                        audio.fade();
                        return Ok(true);
                    }
                }
            }
            if self.page == Some(Page::Trade) && camera == 449. {
                preview.hide();
                self.page = None;
                match trade::run(self, game, pad, ui, &mut audio) {
                    Ok(false) => return Ok(false),
                    Ok(true) => (),
                    Err(error) => report(&error, pad, ui),
                }
                arrival = Some(Fade::Black(32));
                audio.music(&game.library, 29, 1.);
                idle = 0;
                repeat = Repeat::default();
                continue;
            }
            if self.story.is_none()
                && matches!(self.page, Some(Page::Story | Page::Force | Page::Collection))
                && camera == 449.
                && !preview_capture()
            {
                self.page = match self.select_player(game, pad, ui, &mut audio) {
                    Some(true) => self.page,
                    Some(false) => None,
                    None => return Ok(false),
                };
                if !matches!(self.page, Some(Page::Story | Page::Force | Page::Collection)) {
                    arrival = Some(Fade::Black(32));
                }
                idle = 0;
                repeat = Repeat::default();
                continue;
            }
            if self.page == Some(Page::Collection) && camera == 449. {
                preview.hide();
                self.page = None;
                let result = (|| {
                    if self.story.is_none() {
                        self.story = Some(story::Session::open(game)?);
                    }
                    let stock = self.story.as_ref().and_then(story::Session::collection);
                    collection::run(game, pad, ui, &mut audio, &mut preview, stock)
                })();
                match result {
                    Ok(collection::Action::Quit) => return Ok(false),
                    Ok(collection::Action::Leader(index)) => self.choice.player = index,
                    Ok(collection::Action::Back) => (),
                    Err(e) => report(&e, pad, ui),
                }
                arrival = Some(Fade::Black(32));
                preview.hide();
                audio.music(&game.library, 29, 1.);
                idle = 0;
                repeat = Repeat::default();
                continue;
            }
            if matches!(self.page, Some(Page::Story | Page::Force)) && camera == 449. {
                preview.hide();
                let force = self.page == Some(Page::Force);
                self.page = None;
                #[cfg(all(feature = "preview", not(target_os = "vita")))]
                if std::env::var_os("CAPSULE_CAPTURE").is_some() {
                    self.page = Some(Page::Replay);
                    continue;
                }
                let action = (|| -> Result<story::Action> {
                    if self.story.is_none() {
                        self.story = Some(story::Session::open(game)?);
                    }
                    self.story.as_mut().unwrap().run(game, pad, ui, &mut audio, force)
                })();
                if let Some(leave) = self.story_action(action, pad, ui) {
                    return Ok(leave);
                }
                if self.demo == Some(demo::Mode::Opening) {
                    self.demo = None;
                    if !desk.opening_without_logos(game, ui, pad, &mut audio)? {
                        return Ok(false);
                    }
                    camera = 400.;
                    speed = 0.;
                    idle = 0;
                    repeat = Repeat::default();
                    continue;
                }
                arrival = Some(Fade::Black(32));
                audio.music(&game.library, 29, 1.);
                idle = 0;
                repeat = Repeat::default();
                continue;
            }
            pad.read();
            if pad.pressed & QUIT != 0 {
                #[cfg(all(feature = "preview", not(target_os = "vita")))]
                ensure!(!force_test, "Force Battle did not deploy");
                #[cfg(all(feature = "preview", not(target_os = "vita")))]
                if online_test {
                    ensure!(
                        self.page.is_none()
                            && self.selected == desk::ONLINE
                            && self.story.is_some()
                            && self.player == 1,
                        "Online return changed the desk or player"
                    );
                    checkpoint!("Online: returned to the globe with player 2");
                }
                return Ok(false);
            }
            #[cfg(any(vita_debugger, feature = "preview"))]
            if self.page.is_none()
                && camera == 449.
                && GEARS[self.selected] == Page::Versus
                && pad.held & (L | R) == (L | R)
                && pad.pressed & (CROSS | CIRCLE | TRIANGLE) != 0
            {
                self.room_check = Some(if pad.pressed & CROSS != 0 {
                    room_check::Mode::First
                } else if pad.pressed & CIRCLE != 0 {
                    room_check::Mode::Second
                } else {
                    room_check::Mode::Join
                });
                audio.fade();
                return Ok(true);
            }
            #[cfg(vita_debugger)]
            if pad.pressed & SQUARE != 0 && self.page != Some(Page::Versus) && self.remote.status.is_none() {
                if let Err(e) = choose_remote(&mut self.remote, ui, pad) {
                    report(&e, pad, ui);
                }
                continue;
            }
            let mut buttons = pad.pressed | repeat.read(pad);
            #[cfg(all(feature = "preview", not(target_os = "vita")))]
            if std::env::var_os("CAPSULE_CAPTURE").is_some()
                && camera == 449.
                && !demo::capturing()
                && !force_test
                && !online_test
            {
                let story = std::env::var("CAPSULE_MISSION")
                    .ok()
                    .and_then(|s| s.parse::<usize>().ok())
                    .and_then(|n| n.checked_sub(1))
                    .filter(|&n| n < game.missions.len());
                if let Some(i) = story {
                    self.mission = i;
                }
                buttons = if self.page.is_none() {
                    if self.selected == 0 && story.is_none() {
                        if matches!(
                            std::env::var("CAPSULE_CAPTURE").as_deref(),
                            Ok("challenge" | "challenge_menu")
                        ) {
                            UP
                        } else {
                            LEFT
                        }
                    } else {
                        CROSS
                    }
                } else if age > 18 && (preview.ready() || age > 600) {
                    CROSS
                } else {
                    0
                };
            }
            if buttons & TRIANGLE != 0 && self.page != Some(Page::Options) {
                self.options.workers = self.options.workers % 3 + 1;
                audio.sound(119);
            }
            if camera < 449. {
                speed = (speed + 1. / 30.).min(1.);
                camera = (camera + speed).min(449.);
                if buttons & (START | CROSS) != 0 {
                    camera = 449.;
                }
            } else if self.page == Some(Page::Options) && camera < 589. {
                camera = camera.max(549.) + 1.;
            } else if self.page != Some(Page::Options) && camera > 449. {
                camera -= 1.;
                if camera <= 549. {
                    camera = 449.;
                }
            } else if let Some(page) = self.page {
                if page == Page::Versus && buttons & SQUARE != 0 && self.force_battle.is_none() {
                    Fade::Black(30).leave(ui, |ui, _| {
                        self.desk_frame(game, &mut desk, camera, &mut preview, ui)
                    })?;
                    arrival = Some(Fade::Black(30));
                    if self.story.is_none() && !preview_capture() {
                        match self.select_player(game, pad, ui, &mut audio) {
                            Some(true) => (),
                            Some(false) => continue,
                            None => return Ok(false),
                        }
                    }
                    if let Err(e) = self.open_force_battle(game) {
                        report(&e, pad, ui);
                    } else {
                        preview.hide();
                        audio.sound(122);
                        audio.music(&game.library, 21, 1.);
                    }
                    continue;
                }
                if let Some(battle) = &mut self.force_battle {
                    if buttons & CIRCLE != 0 {
                        Fade::Black(30).leave(ui, |ui, _| {
                            desk.show(camera, None)?;
                            battle.draw(game, &mut preview, ui)
                        })?;
                        arrival = Some(Fade::Black(30));
                        self.force_battle = None;
                        preview.stage_panel = None;
                        audio.sound(123);
                        audio.music(&game.library, 29, 1.);
                        preview.hide();
                        continue;
                    }
                    battle.change(buttons, repeat.ticks, &mut audio);
                    if buttons & (CROSS | START) != 0 {
                        if !battle.ready() {
                            checkpoint!("Force Battle: refused over-budget lineup");
                            audio.sound(125);
                            continue;
                        }
                        #[cfg(all(feature = "preview", not(target_os = "vita")))]
                        if force_test {
                            battle.check_choices(&self.story.as_ref().unwrap().campaign, pad)?;
                            pad.script = Some(
                                [0, START, 0, CROSS]
                                    .into_iter()
                                    .chain([0; 18])
                                    .chain([CROSS])
                                    .chain([0; 92])
                                    .collect(),
                            );
                        }
                        let selected = battle.setup.force(0).map(|force| force.number - 1);
                        let limit = battle.setup.energy[0];
                        Fade::Black(30).towards(ui, game, Some(Destination::Selector), |ui, _| {
                            desk.show(camera, None)?;
                            battle.draw(game, &mut preview, ui)
                        })?;
                        preview.release();
                        let session = self.story.as_mut().context("Missing Versus player")?;
                        let next = session.choose_for_match(
                            game,
                            pad,
                            ui,
                            &mut audio,
                            selected,
                            Alternative::Random,
                            limit,
                        );
                        let next = match next {
                            Ok(next) => next,
                            Err(error) => {
                                if preview_capture() {
                                    return Err(error);
                                }
                                report(&error, pad, ui);
                                Next::Back
                            }
                        };
                        // Force Edit can change either force or remove one of
                        // them. Preserve file numbers, not compacted indices.
                        battle.refresh(game, &session.campaign, next)?;
                        #[cfg(all(feature = "preview", not(target_os = "vita")))]
                        if force_test {
                            ensure!(next == Next::Fight(selected), "Force Battle confirmation failed");
                            battle.check_choices(&session.campaign, pad)?;
                            pad.script = None;
                        }
                        repeat = Repeat::default();
                        match next {
                            Next::Quit => return Ok(false),
                            Next::Back => {
                                arrival = Some(Fade::Black(30));
                                audio.music(&game.library, 21, 1.);
                                continue;
                            }
                            Next::Fight(_) if !battle.ready() => {
                                arrival = Some(Fade::Black(30));
                                audio.music(&game.library, 21, 1.);
                                audio.sound(125);
                                continue;
                            }
                            Next::Fight(_) => (),
                        }
                        self.choice.mission = None;
                        self.choice.challenge = None;
                        audio.fade();
                        audio.sound(124);
                        return Ok(true);
                    }
                    ui.begin();
                    desk.show(camera, None)?;
                    battle.draw(game, &mut preview, ui)?;
                    #[cfg(all(feature = "preview", not(target_os = "vita")))]
                    if force_test {
                        battle.capture(&preview, ui, pad)?;
                    }
                    ui.finish();
                    continue;
                }
                if page == Page::Options && buttons != 0 {
                    match self.tv_input(buttons) {
                        options::TvAction::Main => (),
                        options::TvAction::Credits => {
                            audio.sound(122);
                            Fade::Black(32).leave(ui, |ui, _| {
                                self.desk_frame(game, &mut desk, camera, &mut preview, ui)
                            })?;
                            match credits::show(game, &mut desk, ui, pad, &mut audio) {
                                Ok(false) => return Ok(false),
                                Ok(true) => (),
                                Err(e) => report(&e, pad, ui),
                            }
                            arrival = Some(Fade::Black(32));
                            repeat = Repeat::default();
                            continue;
                        }
                        action => {
                            audio.sound(if action == options::TvAction::Refused {
                                125
                            } else if buttons & CIRCLE != 0 {
                                123
                            } else if buttons & (CROSS | START | TRIANGLE) != 0 {
                                122
                            } else {
                                119
                            });
                            buttons = 0;
                        }
                    }
                }
                if buttons & CIRCLE != 0 {
                    if page == Page::Options
                        && let Err(e) = self.options.save()
                    {
                        report(&e, pad, ui);
                    }
                    audio.sound(123);
                    Fade::Black(30).leave(ui, |ui, _| {
                        self.desk_frame(game, &mut desk, camera, &mut preview, ui)
                    })?;
                    self.page = None;
                    arrival = Some(Fade::Black(32));
                    preview.hide();
                    self.cleared = false;
                    idle = 0;
                    continue;
                } else {
                    if buttons & SELECT != 0 && matches!(page, Page::Versus | Page::Challenge | Page::Replay)
                    {
                        if self.story.is_none() && !preview_capture() {
                            Fade::Black(30).leave(ui, |ui, _| {
                                self.desk_frame(game, &mut desk, camera, &mut preview, ui)
                            })?;
                            arrival = Some(Fade::Black(30));
                            match self.select_player(game, pad, ui, &mut audio) {
                                Some(true) => (),
                                Some(false) => continue,
                                None => return Ok(false),
                            }
                        }
                        if self.story.is_none() {
                            match story::Session::open(game) {
                                Ok(s) => self.story = Some(s),
                                Err(e) => {
                                    report(&e, pad, ui);
                                    continue;
                                }
                            }
                        }
                        self.quick_force = if self.quick_force.is_some() {
                            None
                        } else {
                            self.story.as_ref().map(|s| s.campaign.stock.active)
                        };
                        audio.sound(119);
                        if arrival.is_some() {
                            continue;
                        }
                    }
                    if page != Page::Options || self.tv_page == options::Panel::Settings {
                        self.change(game, page, buttons, &mut audio);
                    }
                    if buttons & (CROSS | START) != 0 {
                        match page {
                            Page::Replay | Page::Versus | Page::Challenge => {
                                if page == Page::Replay && game.missions.is_empty() {
                                    audio.sound(125);
                                    continue;
                                }
                                // Start remains the no-file shortcut for a
                                // single borg. Cross opens the force disk.
                                let pick = !preview_capture()
                                    && (buttons & CROSS != 0 || self.quick_force.is_some());
                                if pick {
                                    let next = self.story.is_some().then_some(Destination::Selector);
                                    Fade::Black(30).towards(ui, game, next, |ui, _| {
                                        self.desk_frame(game, &mut desk, camera, &mut preview, ui)
                                    })?;
                                    preview.release();
                                    if self.story.is_none() {
                                        match self.select_for(
                                            game,
                                            pad,
                                            ui,
                                            &mut audio,
                                            Some(Destination::Selector),
                                        ) {
                                            Some(true) => (),
                                            Some(false) => {
                                                arrival = Some(Fade::Black(30));
                                                continue;
                                            }
                                            None => return Ok(false),
                                        }
                                    }
                                    let session = self.story.as_mut().context("Missing battle player")?;
                                    let next = session.choose_for_match(
                                        game,
                                        pad,
                                        ui,
                                        &mut audio,
                                        self.quick_force,
                                        Alternative::Single(self.choice.player),
                                        2000,
                                    );
                                    repeat = Repeat::default();
                                    match next {
                                        Err(error) => {
                                            if preview_capture() {
                                                return Err(error);
                                            }
                                            report(&error, pad, ui);
                                            audio.music(&game.library, 29, 1.);
                                            arrival = Some(Fade::Black(30));
                                            continue;
                                        }
                                        Ok(Next::Quit) => return Ok(false),
                                        Ok(Next::Back) => {
                                            audio.music(&game.library, 29, 1.);
                                            arrival = Some(Fade::Black(30));
                                            continue;
                                        }
                                        Ok(Next::Fight(index)) => self.quick_force = index,
                                    }
                                }
                                self.choice.mission = (page == Page::Replay).then_some(self.mission);
                                self.choice.challenge = (page == Page::Challenge).then_some((self.course, 0));
                                self.cleared = false;
                                checkpoint!("Battle setup accepted: {page:?}, selector={pick}");
                                audio.fade();
                                audio.sound(124);
                                if !pick {
                                    Fade::Black(32).leave(ui, |ui, _| {
                                        self.desk_frame(game, &mut desk, camera, &mut preview, ui)
                                    })?;
                                }
                                return Ok(true);
                            }
                            Page::Quit => {
                                Fade::Black(32).leave(ui, |ui, _| {
                                    self.desk_frame(game, &mut desk, camera, &mut preview, ui)
                                })?;
                                return Ok(false);
                            }
                            Page::Options if self.row == 7 => {
                                self.change(game, page, SELECT, &mut audio);
                            }
                            Page::Options if self.row != 5 => (),
                            Page::Options if self.row == 5 => {
                                Fade::Black(32).leave(ui, |ui, _| {
                                    self.desk_frame(game, &mut desk, camera, &mut preview, ui)
                                })?;
                                if let Err(e) = self.options.save() {
                                    report(&e, pad, ui);
                                }
                                self.page = None;
                                if !desk.opening(game, ui, pad, &mut audio)? {
                                    return Ok(false);
                                }
                                camera = 400.;
                                speed = 0.;
                            }
                            _ => {
                                Fade::Black(30).leave(ui, |ui, _| {
                                    self.desk_frame(game, &mut desk, camera, &mut preview, ui)
                                })?;
                                if page == Page::Options
                                    && let Err(e) = self.options.save()
                                {
                                    report(&e, pad, ui);
                                }
                                audio.sound(122);
                                self.page = None;
                                arrival = Some(Fade::Black(32));
                                preview.hide();
                                continue;
                            }
                        }
                    }
                }
            } else {
                if buttons & SELECT != 0 {
                    Fade::Light(32).leave(ui, |ui, _| {
                        self.desk_frame(game, &mut desk, camera, &mut preview, ui)
                    })?;
                    if self.select_player(game, pad, ui, &mut audio).is_none() {
                        return Ok(false);
                    }
                    idle = 0;
                    repeat = Repeat::default();
                    arrival = Some(Fade::Black(32));
                    continue;
                }
                let previous = self.selected;
                if desk.touch(&mut self.selected, buttons != 0)? {
                    buttons |= CROSS;
                }
                idle = if buttons != 0 || pad.held != 0 || desk.touching() || previous != self.selected {
                    0
                } else {
                    idle + 1
                };
                let next = desk.direction(self.selected, buttons)?;
                if previous != next {
                    audio.sound(119);
                    self.selected = next;
                }
                if buttons & (CROSS | START | CIRCLE) != 0 {
                    let page = if buttons & CIRCLE != 0 {
                        Page::Quit
                    } else {
                        GEARS[self.selected]
                    };
                    audio.sound(122);
                    let shade = match page {
                        Page::Force if self.story.is_some() => Fade::Black(32),
                        Page::Quit | Page::Online => Fade::Black(32),
                        _ => Fade::Light(32),
                    };
                    // Start on the gear retains direct access to Quick Versus.
                    quick = page == Page::Versus && buttons & START != 0;
                    #[cfg(all(feature = "preview", not(target_os = "vita")))]
                    if page == Page::Versus && preview_capture() {
                        quick = std::env::var("CAPSULE_CAPTURE").as_deref() != Ok("versus_menu");
                    }
                    let next = page.destination().filter(|_| {
                        !quick && (self.story.is_some() || matches!(page, Page::Challenge | Page::Versus))
                    });
                    shade.towards(ui, game, next, |ui, _| {
                        self.desk_frame(game, &mut desk, camera, &mut preview, ui)
                    })?;
                    self.page = Some(page);
                    #[cfg(vita_debugger)]
                    checkpoint!("Desk selected: {page:?}");
                    self.quick_force = None;
                    self.row = if page == Page::Options {
                        options::ORDER[0]
                    } else {
                        0
                    };
                    age = 0;
                    arrival = match page {
                        Page::Versus | Page::Challenge | Page::Replay => Some(Fade::Light(30)),
                        Page::Options | Page::Quit => Some(shade),
                        _ => None,
                    };
                    continue;
                }
                if idle == desk.patience() {
                    idle = 0;
                    match desk.leave_for_demo(ui, pad, &mut audio)? {
                        demo::Mode::Quit => return Ok(false),
                        demo::Mode::Requested => {
                            self.selected = 0;
                            self.demo = Some(demo::Mode::Requested);
                            return Ok(true);
                        }
                        _ => audio.music(&game.library, 29, 1.),
                    }
                }
            }
            ui.begin();
            let active = self.page.is_none() && camera == 449.;
            self.desk_frame(game, &mut desk, camera, &mut preview, ui)?;
            if active {
                capture(ui, "menu", true)?;
            } else if self.page.is_some() {
                capture(ui, "setup", age == 16)?;
            }
            ui.finish();
            age = age.wrapping_add(1);
        }
    }

    pub fn force(&self) -> Option<(&crate::campaign::Stock, usize)> {
        Some((&self.story.as_ref()?.campaign.stock, self.quick_force?))
    }

    fn desk_frame(
        &self,
        game: &Game,
        desk: &mut desk::Desk,
        camera: f32,
        preview: &mut Preview,
        ui: &mut Ui,
    ) -> Result<()> {
        let active = self.page.is_none() && camera == 449.;
        desk.show(camera, active.then_some(self.selected))?;
        if self.page == Some(Page::Options) {
            if preview.tv.is_none() {
                preview.tv = Some(options::Television::load(game)?);
            }
            preview
                .tv
                .as_ref()
                .unwrap()
                .draw(self, desk.camera_at(camera)?, ui);
        } else if let Some(battle) = &self.force_battle {
            battle.draw(game, preview, ui)?;
        } else if let Some(page @ (Page::Versus | Page::Challenge | Page::Replay | Page::Quit)) = self.page {
            self.draw(game, page, preview, ui)?;
        } else if active && !preview_capture() {
            let text = self.story.as_ref().map_or_else(
                || "Select   Player files".to_owned(),
                |s| format!("Select   P{}   {}", self.player + 1, s.campaign.name),
            );
            ui.rect([12., 500., 236., 34.], DARK);
            ui.text(22., 505., 22., &text, WHITE);
        }
        Ok(())
    }

    fn change(&mut self, game: &Game, page: Page, b: u32, audio: &mut Audio<'_>) {
        if page == Page::Options && b & SELECT != 0 {
            self.options = options::Options::default();
            audio.send(self.options.levels());
            audio.sound(122);
            return;
        }
        let rows = match page {
            Page::Replay | Page::Challenge => 2,
            Page::Versus => 4,
            Page::Options => options::ORDER.len(),
            _ => 1,
        };
        let vertical = i32::from(b & DOWN != 0) - i32::from(b & UP != 0);
        self.row = if page == Page::Options {
            let i = options::ORDER.iter().position(|&i| i == self.row).unwrap_or(0);
            options::ORDER[wrap(i, vertical, rows)]
        } else {
            wrap(self.row, vertical, rows)
        };
        let step = i32::from(b & RIGHT != 0) - i32::from(b & LEFT != 0)
            + 10 * (i32::from(b & R != 0) - i32::from(b & L != 0));
        if vertical != 0 || step != 0 {
            audio.sound(119);
        }
        if step == 0 {
            return;
        }
        if matches!(page, Page::Replay | Page::Challenge | Page::Versus)
            && self.row == 0
            && let Some((stock, selected)) = self.force()
        {
            self.quick_force = Some(wrap(selected, step, stock.forces.len()));
            return;
        }
        let c = &mut self.choice;
        let len = game.roster.len();
        match (page, self.row) {
            (Page::Replay | Page::Challenge | Page::Versus, 0) => c.player = wrap(c.player, step, len),
            (Page::Replay, 1) => self.mission = wrap(self.mission, step, game.missions.len().max(1)),
            (Page::Challenge, 1) => {
                self.course = wrap(self.course, step, 3);
                self.cleared = false;
            }
            (Page::Versus, 1) => c.enemy = wrap(c.enemy, step, len),
            (Page::Versus, 2) => c.stage = wrap(c.stage, step, game.stages.len()),
            (Page::Versus, 3) => c.skill = wrap(c.skill as usize, step, 16) as u32,
            (Page::Options, _) => self.options.change(self.row, step),
            _ => {}
        }
        if page == Page::Options {
            audio.send(self.options.levels());
            if self.row == 2 {
                audio.voice(&game.library, 0, 0);
            }
        }
    }

    fn draw(&self, game: &Game, page: Page, preview: &mut Preview, ui: &mut Ui) -> Result<()> {
        let c = self.choice;
        let name = |i: usize| {
            let text = &game.index.entries[&game.roster[i]].name;
            if text.is_ascii() {
                text.clone()
            } else {
                format!("No. {:03}", i + 1)
            }
        };
        let title = match page {
            Page::Replay => "MISSION TEST",
            Page::Story | Page::Force | Page::Collection | Page::Trade | Page::Online => unreachable!(),
            Page::Challenge => "CHALLENGE",
            Page::Versus => "VERSUS",
            Page::Options => unreachable!(),
            Page::Quit => "QUIT GAME?",
        };
        ui.overlay([5, 12, 30, 170]);
        if page == Page::Quit {
            ui.rect([146., 163., 668., 218.], DARK);
            ui.centred(480., 187., 48., title, GOLD);
            ui.centred(480., 269., 30., "Cross   Quit     /     Circle   Back", WHITE);
            return Ok(());
        }
        let mut rows = Vec::new();
        let mut extra = String::new();
        let mut model = Some(c.player);
        let stage_name = |id: &capsule_content::definition::common::DefinitionId| {
            let stage = &game.library.stages[id];
            stage
                .name
                .in_languages(["en"])
                .map(str::to_owned)
                .unwrap_or_else(|| {
                    let index = game.stages.iter().position(|s| s == id).unwrap_or(0);
                    format!("Stage {:02}", index + 1)
                })
        };
        match page {
            Page::Replay => {
                rows.push(("Borg", name(c.player)));
                rows.push((
                    "Mission",
                    format!("{:03} / {}", self.mission + 1, game.missions.len()),
                ));
                if let Some(id) = game.missions.get(self.mission) {
                    extra = stage_name(&game.library.missions[id].battle.stage);
                }
            }
            Page::Challenge => {
                rows.push(("Borg", name(c.player)));
                rows.push(("Course", format!("{} battles", game.rounds(self.course)?)));
                extra = if self.cleared {
                    "Course clear!".into()
                } else {
                    "Win each round to advance".into()
                };
            }
            Page::Versus => {
                extra = "Square   Force Battle".into();
                rows.extend([
                    ("Borg", name(c.player)),
                    ("CPU", name(c.enemy)),
                    ("Stage", stage_name(&game.stages[c.stage])),
                    ("CPU level", c.skill.to_string()),
                ]);
                if self.row == 1 {
                    model = Some(c.enemy);
                }
            }
            _ => unreachable!(),
        }
        let mut member = None;
        if let Some((s, selected)) = self.force()
            && matches!(page, Page::Challenge | Page::Versus | Page::Replay)
        {
            let slots = s.paid_at(selected, 2000);
            rows[0] = (
                "Force",
                format!(
                    "{:02}   {}   /   {} ready",
                    selected + 1,
                    s.forces[selected].name,
                    slots.len()
                ),
            );
            if page != Page::Versus || self.row != 1 {
                member = slots.first().map(|&i| &s.units[i]);
                model = member.and_then(|unit| game.roster.iter().position(|id| id == &unit.borg));
            }
        }
        if let Some(index) = model {
            let (colour, level) = member.map_or((None, 0), |unit| {
                (
                    crate::campaign::COLOURS
                        .into_iter()
                        .find(|&name| name == unit.colour),
                    unit.level as i32,
                )
            });
            preview.show_copy(PreviewKey { index, colour }, level, ui)?;
            ui.centred(
                205.,
                408.,
                25.,
                &format!("{:03} / {}", index + 1, game.roster.len()),
                GOLD,
            );
        }
        let x = 386.;
        ui.rect([x, 53., 568., 404.], DARK);
        ui.centred(x + 284., 65., 46., title, GOLD);
        for (i, (label, value)) in rows.iter().enumerate() {
            let y = 135. + 60. * i as f32;
            let selected = i == self.row;
            let height = 52.;
            let top = y + (height - 30.) / 2.;
            ui.rect(
                [x + 16., y, 536., height],
                if selected {
                    [218, 87, 18, 245]
                } else {
                    [27, 61, 99, 236]
                },
            );
            ui.text(x + 31., top, 28., label, if selected { WHITE } else { BLUE });
            let size = (570. / value.len().max(1) as f32).clamp(18., 30.);
            ui.centred(x + 349., top, size, value, WHITE);
            if selected {
                ui.text(x + 167., top, 29., "<", GOLD);
                ui.text(x + 521., top, 29., ">", GOLD);
            }
        }
        ui.centred(x + 284., 355., 26., &extra, WHITE);
        ui.prompt(
            x + 81.,
            415.,
            SELECT,
            if self.quick_force.is_some() {
                "Single borg"
            } else {
                "Saved force (2000 GF)"
            },
        );
        ui.prompt(
            x + 366.,
            415.,
            TRIANGLE,
            &format!("Workers: {}", self.options.workers),
        );
        ui.menu_word(58., 510., "D-pad   Choose");
        ui.prompt(286., 510., CROSS, "Choose force");
        if self.quick_force.is_none() {
            ui.prompt(543., 510., START, "Quick battle");
        }
        ui.prompt(806., 510., CIRCLE, "Back");
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Repeat {
    last: u32,
    ticks: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigation_repeats_after_delay_and_never_repeats_confirm() {
        let mut input = Repeat::default();
        let mut pad = Pad {
            axes: [0, 128],
            held: CROSS,
            ..Default::default()
        };
        assert_eq!(input.read(&pad), LEFT);
        for _ in 0..30 {
            assert_eq!(input.read(&pad), 0);
        }
        assert_eq!(input.read(&pad), LEFT);
        for _ in 0..4 {
            assert_eq!(input.read(&pad), 0);
        }
        assert_eq!(input.read(&pad), LEFT);
        pad.axes = [128, 0];
        assert_eq!(input.read(&pad), UP);
        pad.axes = [128; 2];
        assert_eq!(input.read(&pad), 0);
    }
}
impl Repeat {
    pub(super) fn read(&mut self, pad: &Pad) -> u32 {
        let [x, y] = pad.axes;
        let stick = if y < 60 {
            UP
        } else if y > 196 {
            DOWN
        } else if x < 60 {
            LEFT
        } else if x > 196 {
            RIGHT
        } else {
            0
        };
        self.buttons(pad.held | stick)
    }
    fn digital(&mut self, pad: &Pad) -> u32 {
        self.buttons(pad.held)
    }
    fn buttons(&mut self, now: u32) -> u32 {
        let pressed = now & !self.last;
        if now != self.last {
            self.ticks = 0;
        } else {
            self.ticks = self.ticks.wrapping_add(1);
        }
        self.last = now;
        let events = if self.ticks >= 31 && (self.ticks - 31) % 5 == 0 {
            now
        } else {
            pressed
        };
        events & (UP | DOWN | LEFT | RIGHT | L | R)
    }
}

// Decode only the newest settled selection. The worker never touches GL
// or holds the menu lock. Both endpoints close before the scope joins.
#[derive(Clone, Copy, PartialEq, Eq)]
struct PreviewKey {
    index: usize,
    colour: Option<&'static str>,
}

fn load_previews(
    game: &Game,
    requests: mpsc::Receiver<Option<PreviewKey>>,
    results: mpsc::SyncSender<(PreviewKey, Result<FigureData>)>,
) {
    while let Ok(mut request) = requests.recv() {
        loop {
            match requests.try_recv() {
                Ok(new) => request = new,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => return,
            }
        }
        let Some(i) = request else { continue };
        let data = crate::game::check_memory()
            .and_then(|_| FigureData::for_preview(game, game.roster[i.index].as_str(), i.colour));
        if results.send((i, data)).is_err() {
            return;
        }
    }
}

struct Preview {
    index: Option<PreviewKey>,
    send: mpsc::Sender<Option<PreviewKey>>,
    receive: mpsc::Receiver<(PreviewKey, Result<FigureData>)>,
    cache: Vec<(PreviewKey, Figure)>,
    upload: Option<FigureUpload>,
    stage_panel: Option<force_battle::StagePanel>,
    tv: Option<options::Television>,
    age: u32,
    failed: bool,
}
impl Preview {
    fn release(&mut self) {
        self.hide();
        self.cache.clear();
        self.stage_panel = None;
    }
    fn hide(&mut self) {
        self.index = None;
        self.upload = None;
        let _ = self.send.send(None);
    }
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    fn ready(&self) -> bool {
        self.failed || self.cache.last().is_some_and(|(id, _)| Some(*id) == self.index)
    }
    fn poll(&mut self, index: usize) -> Option<&mut Figure> {
        // A request for the Collection sheet is already a definite choice.
        self.poll_key(PreviewKey { index, colour: None }, true)
    }
    fn poll_key(&mut self, index: PreviewKey, immediate: bool) -> Option<&mut Figure> {
        if self.index != Some(index) {
            self.hide();
            self.index = Some(index);
            self.age = 0;
            self.failed = false;
            if let Some(i) = self.cache.iter().position(|(id, _)| *id == index) {
                let cached = self.cache.remove(i);
                self.cache.push(cached);
            }
        }
        self.age = if immediate && self.age < 7 {
            7
        } else {
            self.age.wrapping_add(1)
        };
        let cached = self.cache.last().is_some_and(|(id, _)| *id == index);
        if self.age == 7 && !cached && self.upload.is_none() {
            self.failed = self.send.send(Some(index)).is_err();
        }
        while let Ok((id, result)) = self.receive.try_recv() {
            if id == index && !cached && self.upload.is_none() {
                match result {
                    Ok(data) => self.upload = Some(data.upload()),
                    Err(e) => {
                        self.failed = true;
                        checkpoint!("Preview {} skipped: {e:#}", id.index);
                    }
                }
            }
        }
        if self.upload.as_mut().is_some_and(FigureUpload::step) {
            let figure = self.upload.take().unwrap().finish();
            if self.cache.len() >= 3 {
                self.cache.remove(0);
            }
            self.cache.push((index, figure));
        }
        self.cache
            .last_mut()
            .filter(|(id, _)| *id == index)
            .map(|(_, f)| f)
    }
    fn show_copy(&mut self, key: PreviewKey, level: i32, ui: &mut Ui) -> Result<()> {
        let angle = if self.index == Some(key) {
            self.age.wrapping_add(1)
        } else {
            1
        } as f32
            * 0.013;
        if let Some(f) = self.poll_key(key, false) {
            let borg = &f.borg.unit().profile().borg;
            let centre = Vec3::Y * borg.body.height * 0.5;
            let distance = borg.body.height.max(borg.body.width).max(1.) * 3.65;
            let eye = centre + Vec3::new(angle.sin(), 0.16, angle.cos()) * distance;
            let projection = Mat4::from_translation(Vec3::new(-0.57, 0.17, 0.))
                * opengl::perspective(36f32.to_radians(), ASPECT, distance / 100., distance * 8.);
            let colour = key.colour.unwrap_or(&borg.default_colour);
            let hp = borg.health_at(colour, level).unwrap_or_default();
            let cost = borg.energy_cost.get(colour).copied().unwrap_or_default();
            ui.centred(205., 369., 28., &format!("HP  {hp}     GF  {cost}"), WHITE);
            f.preview(projection * view::look_at_mat4(eye, centre, Vec3::Y));
            f.borg.advance(Affine3A::IDENTITY)?;
        } else if !self.failed {
            let dots = [".", "..", "..."][(self.age as usize / 12) % 3];
            ui.centred(205., 231., 42., dots, WHITE);
        }
        Ok(())
    }
}
