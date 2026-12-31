use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use capsule_audio::stream::recording_length;
use capsule_content::asset::AssetName;
use capsule_content::library::ContentLibrary;
use tracing::debug;

/// How long the recordings last, each file being looked at once.
#[derive(Debug)]
pub(super) struct RecordingLengths {
    library: Arc<ContentLibrary>,
    /// Lengths of the files, or nothing for one that repeats a part without end.
    known: HashMap<AssetName, Option<Duration>>,
}

impl RecordingLengths {
    /// Knows no file yet.
    pub(super) fn new(library: Arc<ContentLibrary>) -> Self {
        Self {
            library,
            known: HashMap::new(),
        }
    }

    /// Ticks a recording lasts, or nothing when it repeats a part without end.
    ///
    /// A file that cannot be played lasts none.
    pub(super) fn ticks(&mut self, file: &AssetName, tick_rate: u32) -> Option<u32> {
        let library = &self.library;
        let known = self.known.entry(file.clone());
        let length = *known.or_insert_with(|| recording_time(library, file));
        length.map(|length| length_in_ticks(length, tick_rate))
    }
}

/// How long a file lasts, as it says it, or nothing when it repeats a part without end.
///
/// A file that cannot be played lasts no time.
pub fn recording_time(library: &ContentLibrary, file: &AssetName) -> Option<Duration> {
    let length = library.assets.open(file).map_err(anyhow::Error::from);
    length
        .and_then(|file| Ok(recording_length(file)?))
        .unwrap_or_else(|error| {
            debug!("`{file}` has no length: {error:#}");
            Some(Duration::ZERO)
        })
}

/// Ticks until a length is over.
pub(super) fn length_in_ticks(length: Duration, tick_rate: u32) -> u32 {
    (length.as_secs_f64() * f64::from(tick_rate)).ceil() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_is_over_with_its_last_tick() {
        assert_eq!(length_in_ticks(Duration::ZERO, 60), 0);
        assert_eq!(length_in_ticks(Duration::from_millis(500), 60), 30);
        assert_eq!(length_in_ticks(Duration::from_millis(501), 60), 31);
    }
}
