//! What the game warns about, from any thread.

use std::io::{self, Write};
use std::sync::{Mutex, MutexGuard, PoisonError};

use tracing::Level;
use tracing_subscriber::Layer as _;
use tracing_subscriber::filter::{EnvFilter, filter_fn};
use tracing_subscriber::fmt::writer::MakeWriterExt as _;
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;

/// How the names of the parts of the game start, unlike those of what it is built on.
const OWN_TARGETS: &str = "capsule";

static WARNINGS: Mutex<Vec<u8>> = Mutex::new(Vec::new());

/// Receives every warning of the game.
#[derive(Debug)]
struct WarningLog;

fn warnings() -> MutexGuard<'static, Vec<u8>> {
    WARNINGS.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Write for WarningLog {
    fn write(&mut self, text: &[u8]) -> io::Result<usize> {
        warnings().write(text)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Keeps every warning of the game from now on, and shows what `RUST_LOG` asks for.
pub fn listen() {
    let kept = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .without_time()
        .with_writer((|| WarningLog).with_max_level(Level::WARN))
        .with_filter(filter_fn(|metadata| metadata.target().starts_with(OWN_TARGETS)));
    let shown = tracing_subscriber::fmt::layer().with_writer(io::stderr);
    let filter = EnvFilter::from_default_env().add_directive(Level::WARN.into());
    // Another test may already listen, which is as good.
    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(kept)
        .with(shown)
        .try_init();
}

/// Takes the warnings kept since the last call, each one once.
pub fn take() -> Vec<String> {
    let text = std::mem::take(&mut *warnings());
    let mut lines: Vec<String> = String::from_utf8_lossy(&text)
        .lines()
        .map(str::to_owned)
        .collect();
    lines.sort_unstable();
    lines.dedup();
    lines
}
