use anyhow::Context as _;
use capsule_content::library::ContentPaths;
use clap::Args;
use tracing::warn;
use winit::event_loop::EventLoop;

use super::audio_options::AudioOptions;
use super::own_copy::{OwnCopy, recovered_program, start_again};
use super::{ContentOptions, OnlineOptions, StartOptions, program_setup};
use crate::input::bindings::BindingsFile;
use crate::launcher::{UpdatePlace, update_source};
use crate::window::{GameApplication, WindowSetup, read_icon};

/// Name of the file of the keys in the content of the game.
pub(super) const CONTROLS_FILE: &str = "controls.toml";
/// Name of the file of the picture of the window among the assets shipped with the game.
const ICON_FILE: &str = "icon.png";

/// Play in a window.
#[derive(Debug, Clone, Args)]
pub struct PlayCommand {
    /// Open the window without leaving the current one.
    #[arg(long, env = "CAPSULE_BACKGROUND")]
    pub background: bool,
    /// Start the game at once, without waiting for the player, as a screen or a battle that is asked for does.
    #[arg(long = "play", env = "CAPSULE_PLAY")]
    pub is_direct: bool,
    /// Write in the log how long the pictures take, every ten seconds.
    #[arg(long, env = "CAPSULE_TIMINGS")]
    pub timings: bool,
    /// How loud the game is.
    #[command(flatten)]
    pub audio: AudioOptions,
    /// How the player meets those of other computers.
    #[command(flatten)]
    pub online: OnlineOptions,
}

impl PlayCommand {
    /// Plays until the player leaves.
    ///
    /// # Errors
    /// Fails when the files shipped with the game, the settings, the window or the graphics card cannot be used.
    pub fn run(&self, content: &ContentOptions, start: &StartOptions) -> anyhow::Result<()> {
        if let Some(program) = recovered_program() {
            return start_again(&program).context("the game cannot start again");
        }
        let folder = content.user_folder()?;
        let shipped = content.content_folder()?;
        let mut program = program_setup(content, start, &self.online, self.audio.levels())?;
        program.launcher.is_skipped = self.is_direct || start.is_given();
        if let Some(OwnCopy { folder, release }) = OwnCopy::find() {
            let source = update_source(&folder, &release, &program.online);
            program.launcher.version = Some(release.number);
            program.launcher.updates = source.map(|source| UpdatePlace::Server { game: folder, source });
        }
        let setup = WindowSetup {
            bindings: BindingsFile::open(&shipped.join(CONTROLS_FILE), folder.controls())?,
            icon: read_icon(&ContentPaths::assets_of(&shipped).join(ICON_FILE))
                .inspect_err(|error| warn!("the window has no icon: {error:#}"))
                .ok(),
            takes_focus: !self.background,
            is_timed: self.timings,
            program,
        };
        let mut application = GameApplication::new(setup);
        EventLoop::new()?.run_app(&mut application)?;
        match application.finish()? {
            Some(program) => start_again(&program).context("the next version cannot start"),
            None => Ok(()),
        }
    }
}
