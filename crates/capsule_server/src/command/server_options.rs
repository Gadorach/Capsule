use std::path::PathBuf;

use anyhow::Context as _;
use clap::Parser;
use tokio::runtime;
use tracing::info;
use tracing_subscriber::EnvFilter;

use super::{OpenServer, ServerCommand};
use crate::console;
use crate::settings::DataFolder;

/// Threads that talk to the players and pass what they play, next to the one that keeps the accounts.
const WORKERS: usize = 2;

/// Keeps the accounts, the parties, the ranking and the tournaments of the players who meet online.
#[derive(Debug, Clone, Parser)]
#[command(version)]
pub struct ServerOptions {
    /// What to do instead of letting the players in.
    #[command(subcommand)]
    command: Option<ServerCommand>,
    /// Folder where the server keeps everything it has.
    #[arg(long, env = "CAPSULE_SERVER_DATA", default_value = "data")]
    data: PathBuf,
    /// Port the server listens to, or nothing for one that is free.
    ///
    /// The players find the server without it, and talk to it directly sooner when it is open.
    #[arg(long, env = "CAPSULE_SERVER_PORT")]
    port: Option<u16>,
    /// What is written while the server runs.
    #[arg(long, env = "CAPSULE_SERVER_LOG", default_value = "warn,capsule_server=info")]
    log: String,
}

impl ServerOptions {
    /// Runs the server until its owner stops it, or does what they ask instead.
    ///
    /// # Errors
    /// Fails when a file or the network cannot be used.
    pub fn run(self) -> anyhow::Result<()> {
        let filter: EnvFilter = self
            .log
            .parse()
            .context("what is written cannot be chosen like that")?;
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_target(false)
            .init();
        if let Some(ServerCommand::Release(release)) = self.command {
            return release.run();
        }
        // The games do not wait while the accounts are written.
        let runtime = runtime::Builder::new_multi_thread()
            .worker_threads(WORKERS)
            .enable_all()
            .build();
        runtime
            .context("the server has no thread")?
            .block_on(self.serve())
    }

    async fn serve(self) -> anyhow::Result<()> {
        let server = OpenServer::open(&DataFolder::open(self.data)?, self.port).await?;
        let orders = console::listen()?;
        info!("the server is ready, and its key is {}", server.key);
        Ok(server.run(orders).await?)
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;

    use super::*;

    #[test]
    fn every_choice_can_come_from_the_environment() {
        let mut command = ServerOptions::command();
        command.build();
        for command in [&command].into_iter().chain(command.get_subcommands()) {
            for argument in command.get_arguments() {
                let is_own = !["help", "version"].contains(&argument.get_id().as_str());
                assert!(!is_own || argument.get_env().is_some(), "{argument}");
            }
        }
    }

    #[test]
    fn the_server_starts_without_any_command() {
        let started = ServerOptions::try_parse_from(["capsule-server", "--data=data", "--port=4000"]);
        let started = started.expect("the usual start");
        assert!(started.command.is_none());
        assert_eq!(started.port, Some(4000));
        let release = [
            "capsule-server",
            "release",
            "--from=a",
            "--to=b",
            "--number=2026.12.30.2",
        ];
        let release = ServerOptions::try_parse_from(release).expect("a release");
        assert!(matches!(release.command, Some(ServerCommand::Release(_))));
    }
}
