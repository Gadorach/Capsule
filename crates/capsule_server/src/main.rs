//! The server of the players who meet online.

use capsule_server::command::ServerOptions;
use clap::Parser as _;

fn main() -> anyhow::Result<()> {
    ServerOptions::parse().run()
}
