use clap::Subcommand;

use super::ReleaseCommand;

/// What the program does instead of letting the players in.
#[derive(Debug, Clone, Subcommand)]
pub enum ServerCommand {
    /// Makes a release of the game, which the server gives to the players.
    Release(ReleaseCommand),
}
