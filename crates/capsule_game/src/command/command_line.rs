use std::path::PathBuf;

use clap::{Parser, Subcommand};

use super::{CaptureCommand, ContentOptions, ExportCommand, MeasureCommand, PlayCommand, StartOptions};

/// Fights between small robots, with the disc of the player.
#[derive(Debug, Parser)]
#[command(version, about, subcommand_precedence_over_arg = true)]
pub struct CommandLine {
    /// Where the content is.
    #[command(flatten)]
    pub content: ContentOptions,
    /// What the game starts with.
    #[command(flatten)]
    pub start: StartOptions,
    /// Messages to show, such as `info` or `capsule_simulation=debug`.
    #[arg(
        long,
        global = true,
        env = "CAPSULE_LOG",
        default_value = "warn,wgpu_hal=error,gilrs=error,capsule=info"
    )]
    pub log: String,
    /// How to play.
    #[command(flatten)]
    pub play: PlayCommand,
    /// What to do instead of playing.
    #[command(subcommand)]
    pub command: Option<Command>,
}

impl CommandLine {
    /// Whether the player sees the program in a window.
    pub const fn has_window(&self) -> bool {
        self.command.is_none()
    }

    /// The file that receives the log of the game, which the other commands do not write.
    pub fn log_file(&self) -> Option<PathBuf> {
        let folder = self.has_window().then(|| self.content.user_folder().ok())?;
        folder.map(|folder| folder.log())
    }

    /// Does what the player asks.
    ///
    /// # Errors
    /// Fails when the game or the command does.
    pub fn run(&self) -> anyhow::Result<()> {
        let (content, start) = (&self.content, &self.start);
        match &self.command {
            None => self.play.run(content, start),
            Some(Command::Capture(capture)) => capture.run(content, start),
            Some(Command::Export(export)) => export.run(content),
            Some(Command::Measure(measure)) => measure.run(content, start),
        }
    }
}

/// What the program does instead of playing.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Play without any window and save a picture.
    Capture(Box<CaptureCommand>),
    /// Write the definitions in use as files, as a base for mods.
    Export(ExportCommand),
    /// Play without any window, as if on a display, and measure how long the pictures take.
    Measure(MeasureCommand),
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;

    #[test]
    fn the_command_line_is_consistent() {
        CommandLine::command().debug_assert();
    }

    #[test]
    fn the_battle_can_be_told_before_or_after_the_command() {
        let battle = ["--borg", "pl0000,pl0a00", "--opponent"];
        let capture = ["capture", "--output", "picture.png"];
        for arguments in [[battle, capture], [capture, battle]] {
            let line = CommandLine::try_parse_from(["capsule"].iter().chain(arguments.as_flattened()))
                .expect("a valid command line");
            assert!(matches!(line.command, Some(Command::Capture(_))));
            assert_eq!(line.start.battle.borg.len(), 2);
            assert_eq!(
                line.start.battle.opponent.map(|opponents| opponents.len()),
                Some(0)
            );
        }
    }

    #[test]
    fn every_argument_can_come_from_the_environment() {
        let root = CommandLine::command();
        for command in root.get_subcommands().chain([&root]) {
            for argument in command.get_arguments() {
                let has_variable = argument.get_env().is_some();
                assert!(has_variable, "{} of {}", argument.get_id(), command.get_name());
            }
        }
    }
}
