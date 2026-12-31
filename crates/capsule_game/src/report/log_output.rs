use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tracing::{info, warn};
use tracing_subscriber::filter::ParseError;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, fmt};

/// Ending of the log of the previous start.
const PREVIOUS_EXTENSION: &str = "previous.log";

/// Starts the log on the console, and in a file when there is one.
///
/// # Errors
/// Fails when the filter is not valid.
pub fn start_log(filter: &str, file: Option<&Path>) -> Result<Option<PathBuf>, ParseError> {
    let created = file.map(|path| create(path).map(|created| (path, created)));
    let (kept, failure) = match created {
        Some(Ok(kept)) => (Some(kept), None),
        Some(Err(error)) => (None, Some(error)),
        None => (None, None),
    };
    let (path, file) = kept.unzip();
    let in_file = file.map(|file| fmt::layer().with_ansi(false).with_writer(Mutex::new(file)));
    tracing_subscriber::registry()
        .with(EnvFilter::try_new(filter)?)
        .with(fmt::layer())
        .with(in_file)
        .init();
    if let Some(error) = failure {
        warn!(%error, "the log is not written in a file");
    }
    info!(
        version = env!("CARGO_PKG_VERSION"),
        system = std::env::consts::OS,
        "started"
    );
    Ok(path.map(Path::to_owned))
}

/// Creates the file of a log, the one of the previous start being kept next to it.
fn create(path: &Path) -> io::Result<File> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    if path.is_file() {
        fs::rename(path, path.with_extension(PREVIOUS_EXTENSION))?;
    }
    File::create(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_previous_log_is_kept() {
        let folder = std::env::temp_dir().join(format!("capsule_log_{}", std::process::id()));
        let path = folder.join("capsule.log");
        create(&path).expect("a first log");
        fs::write(&path, "first").expect("a log");
        create(&path).expect("a second log");
        let previous = fs::read_to_string(folder.join("capsule.previous.log"));
        let current = fs::read_to_string(&path);
        fs::remove_dir_all(&folder).expect("the folder is removed");
        assert_eq!(previous.expect("the previous log"), "first");
        assert_eq!(current.expect("the current log"), "");
    }
}
