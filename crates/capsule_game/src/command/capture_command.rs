use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context as _, ensure};
use capsule_content::library::ContentLibrary;
use capsule_render::device::{GraphicsDevice, PictureTarget};
use capsule_render::renderer::DrawTarget;
use clap::Args;
use egui::RawInput;
use image::ExtendedColorType;
use tracing::info;
use wgpu::{CommandEncoder, CommandEncoderDescriptor};

use super::editor_capture::{CapturedProgram, EditorCapture};
use super::offscreen_options::OffscreenOptions;
use super::play_command::CONTROLS_FILE;
use super::told_update::ToldUpdate;
use super::{ContentOptions, OnlineOptions, StartOptions, program_setup};
use crate::activity::{FirstActivity, GameSession, SessionSetup};
use crate::audio::GameSounds;
use crate::drawing::{GamePicture, PictureLayout, PicturePainter};
use crate::input::bindings::{BindingDevice, BindingsFile};
use crate::input::{ControlSheet, KeyNames};
use crate::interface::{BattleMenu, InterfacePainter, InterfaceTexts, MenuContent, MenuPage};
use crate::launcher::{StartProblem, UpdatePlace};
use crate::program::{Program, SessionLoader};
use crate::settings::PlayerSettings;

/// Pictures drawn, one per second, so that the interface is complete on the last one.
const INTERFACE_PASSES: u32 = 3;

/// Play without any window and save a picture.
#[derive(Debug, Clone, Args)]
pub struct CaptureCommand {
    /// PNG file to write.
    #[arg(long, env = "CAPSULE_CAPTURE_OUTPUT", value_name = "FILE")]
    pub output: PathBuf,
    /// WAV file that receives what would be heard, which is never played.
    #[arg(long, env = "CAPSULE_CAPTURE_SOUND", value_name = "FILE")]
    pub sound: Option<PathBuf>,
    /// What is played and drawn.
    #[command(flatten)]
    pub offscreen: OffscreenOptions,
    /// Moment of the last tick the picture shows, from its beginning at 0 to its end at 1.
    #[arg(long, env = "CAPSULE_CAPTURE_SHARE", default_value_t = 1.0)]
    pub share: f32,
    /// Show the menu.
    #[arg(long, env = "CAPSULE_CAPTURE_MENU")]
    pub menu: bool,
    /// Page of the menu to show.
    #[arg(long, env = "CAPSULE_CAPTURE_PAGE")]
    pub page: Option<MenuPage>,
    /// Family of the gamepad the player has in hand, as the bindings name it.
    #[arg(long, env = "CAPSULE_CAPTURE_GAMEPAD", value_name = "FAMILY")]
    pub gamepad: Option<String>,
    /// What is done in the editors.
    #[command(flatten)]
    pub tool: EditorCapture,
    /// Go through the whole program, with the rooms where the player meets those of other computers.
    #[arg(long, env = "CAPSULE_CAPTURE_PROGRAM")]
    pub program: bool,
    /// Wait for the player before the game, as in a window.
    #[arg(long, env = "CAPSULE_CAPTURE_LAUNCHER")]
    pub launcher: bool,
    /// What is told there of the next version, which no server is asked for.
    #[arg(long, env = "CAPSULE_CAPTURE_UPDATE", requires = "launcher")]
    pub update: Option<ToldUpdate>,
    /// How the player meets them.
    #[command(flatten)]
    pub online: OnlineOptions,
    /// Hide the gauges of the battle.
    #[arg(long, env = "CAPSULE_CAPTURE_BARE")]
    pub bare: bool,
}

impl CaptureCommand {
    /// Plays and saves the picture, which is the one of the choice of the disc when there is none or when it is refused.
    ///
    /// # Errors
    /// Fails when the content or the graphics card cannot be used, or when the file cannot be written.
    pub fn run(&self, content: &ContentOptions, start: &StartOptions) -> anyhow::Result<()> {
        if self.program || self.launcher || self.tool.is_asked() {
            return self.capture_program(content, start);
        }
        let folder = content.user_folder()?;
        let settings = PlayerSettings::read(&folder.settings())?;
        let library = match content.known_disc(&settings) {
            None => return self.capture_program(content, start),
            Some(disc) => ContentLibrary::load(&content.paths(disc, &settings)?),
        };
        let library = match library.map_err(anyhow::Error::from) {
            Ok(library) => library,
            Err(error) => match StartProblem::of(&error) {
                StartProblem::Other(_) => return Err(error),
                StartProblem::Disc(_) => return self.capture_program(content, start),
            },
        };
        let texts = InterfaceTexts::new(library.texts.clone(), settings.preferred_languages());
        let mut setup = start.session(library, &settings.battle)?;
        setup.saved = folder.saves().read(settings.save)?;
        if let FirstActivity::Battle { is_bare } = &mut setup.first {
            *is_bare = self.bare;
        }
        // The same command always gives the same picture.
        setup.seed = start.seed.unwrap_or_default();
        setup.window = self.offscreen.size();

        let graphics = pollster::block_on(GraphicsDevice::new())?;
        let mut painter = PicturePainter::new(graphics, self.offscreen.pixels());
        let mut session = GameSession::new(setup, painter.scenes.models().clone())?;
        let library = Arc::clone(session.library());
        let (tick_rate, seed) = (session.tick_rate(), session.seed());
        let mut sounds = match &self.sound {
            Some(path) => GameSounds::record(library, path, tick_rate, seed),
            None => GameSounds::unheard(library, tick_rate, seed),
        }?;
        let beginning = Instant::now();
        for (ticks, controls) in self.offscreen.steps() {
            for _ in 0..ticks {
                let inputs = session.inputs(&controls)?;
                session.advance(&inputs)?;
                let orders = session.take_sounds();
                sounds.advance(orders, session.tick_rate())?;
                session.tell_voices(&sounds.voices())?;
            }
        }
        session.settle()?;
        session.finish_portraits();
        sounds.finish()?;
        let ticks: u32 = self.offscreen.hold.iter().map(|held| held.ticks).sum();
        info!(ticks, elapsed = ?beginning.elapsed(), "played");
        let player = session.battle().and_then(|view| view.player());
        if let Some(player) = player.map(|player| player.state()) {
            info!(
                position = %player.position,
                facing = player.facing.degrees(),
                action = %player.body.action,
                animation = ?player.body.animation.current(),
                health = player.health,
                "player"
            );
        }

        let picture = PictureTarget::new(&painter.graphics, self.offscreen.size());
        let pixels = picture.view();
        let target = DrawTarget::new(&pixels, self.offscreen.size());
        let layout = self.offscreen.layout(session.shape());
        let mut menu = BattleMenu::default();
        if self.menu || self.page.is_some() {
            menu.toggle(session.setup());
            menu = menu.on_page(self.page.unwrap_or_default());
        }
        let shipped = content.content_folder()?.join(CONTROLS_FILE);
        let bindings = BindingsFile::open(&shipped, folder.controls())?.bindings()?;
        if let Some(family) = &self.gamepad {
            let is_known = bindings.gamepad.families.contains_key(family);
            ensure!(
                is_known,
                "the bindings have no family of gamepads named `{family}`"
            );
        }
        let gamepad = self.gamepad.clone().map(BindingDevice::Gamepad);
        let devices: Vec<_> = [BindingDevice::Keyboard].into_iter().chain(gamepad).collect();
        let device = devices.last().unwrap_or(&BindingDevice::Keyboard);
        let controls = ControlSheet {
            bindings: &bindings,
            key_names: &KeyNames::default(),
            devices: &devices,
            device,
            adapter_trouble: None,
            press: None,
        };
        let samples = painter.graphics.sample_counts(PictureTarget::FORMAT);
        let mut display = settings.display;
        let session = RefCell::new(session);
        let draw = |painter: &mut PicturePainter, encoder: &mut CommandEncoder, target: DrawTarget| {
            // Those of the picture before are larger on this one.
            session.borrow().finish_pictures();
            session.borrow().draw(painter, encoder, target, self.share);
        };
        self.draw(&mut painter, target, &layout, draw, |ui| {
            let session = &mut *session.borrow_mut();
            let content = MenuContent {
                invitations: &[],
                summoned: None,
                is_loading: false,
                library: session.library(),
                texts: &texts,
                samples: &samples,
                controls,
            };
            menu.show(ui, content, &mut display);
        });
        self.write(&picture, &painter)
    }

    /// Saves the picture of the program once the player has done something in it, which remembers nothing.
    fn capture_program(&self, content: &ContentOptions, start: &StartOptions) -> anyhow::Result<()> {
        let start = StartOptions {
            seed: Some(start.seed.unwrap_or_default()),
            ..start.clone()
        };
        let mut setup = program_setup(content, &start, &self.online, None)?;
        let loader = setup.loader;
        setup.loader = SessionLoader::new(move |source| {
            let session = loader.load(source)?;
            Ok(SessionSetup {
                save_files: None,
                ..session
            })
        });
        setup.folder = None;
        setup.launcher.is_skipped = !self.launcher;
        if let Some(update) = self.update {
            setup.launcher.version = Some(ToldUpdate::own_version()?);
            setup.launcher.updates = Some(UpdatePlace::Told(update.news()?));
        }
        let graphics = pollster::block_on(GraphicsDevice::new())?;
        let mut painter = PicturePainter::new(graphics, self.offscreen.pixels());
        let picture = PictureTarget::new(&painter.graphics, self.offscreen.size());
        let pixels = picture.view();
        let shipped = content.content_folder()?.join(CONTROLS_FILE);
        let bindings = BindingsFile::open(&shipped, content.user_folder()?.controls())?.bindings()?;
        let program = Program::new(setup, &painter, self.offscreen.size());
        let target = DrawTarget::new(&pixels, self.offscreen.size());
        let controls = ControlSheet {
            bindings: &bindings,
            key_names: &KeyNames::default(),
            devices: &[BindingDevice::Keyboard],
            device: &BindingDevice::Keyboard,
            adapter_trouble: None,
            press: None,
        };
        let mut captured = CapturedProgram::new(program, &mut painter, target, controls);
        captured.play(self.offscreen.steps(), &[])?;
        if let Some(place) = self.tool.place() {
            captured.program.open_editors(place);
        }
        captured.play(std::iter::empty(), &self.tool.gesture)?;
        self.write(&picture, &painter)
    }

    fn write(&self, picture: &PictureTarget, painter: &PicturePainter) -> anyhow::Result<()> {
        let picture = picture.read(&painter.graphics)?;
        painter.graphics.check()?;
        let [width, height] = picture.size;
        // A display has no transparency.
        let (pixels, _) = picture.pixels.as_chunks::<4>();
        let pixels: Vec<u8> = pixels
            .iter()
            .flat_map(|[red, green, blue, _]| [*red, *green, *blue])
            .collect();
        image::save_buffer(&self.output, &pixels, width, height, ExtendedColorType::Rgb8)
            .with_context(|| format!("cannot write `{}`", self.output.display()))
    }

    /// Draws the game and the interface over it, until the interface is complete.
    fn draw(
        &self,
        painter: &mut PicturePainter,
        target: DrawTarget,
        layout: &PictureLayout,
        draw: impl Fn(&mut PicturePainter, &mut CommandEncoder, DrawTarget),
        mut content: impl FnMut(&mut egui::Ui),
    ) {
        let mut interface = InterfacePainter::new(&painter.graphics, PictureTarget::FORMAT);
        let mut game = GamePicture::default();
        for second in 0..INTERFACE_PASSES {
            let mut encoder = painter
                .graphics
                .device
                .create_command_encoder(&CommandEncoderDescriptor::default());
            game.draw(painter, &mut encoder, target, layout, &draw);
            let input = RawInput {
                time: Some(second.into()),
                ..RawInput::default()
            };
            let graphics = &painter.graphics;
            interface.draw(graphics, &mut encoder, target, input, &mut content);
            graphics.queue.submit([encoder.finish()]);
        }
    }
}
