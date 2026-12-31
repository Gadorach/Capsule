use std::io::{self, BufReader, Read};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread;

use capsule_audio::adx::AdxFeed;
use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_film::{FilmError, FilmReader};
use tracing::warn;

use super::FilmOpeningError;
use super::film_part::{FilmPart, SoundPart};

const THREAD_NAME: &str = "film";
/// Bytes read at once.
const READING_SIZE: usize = 0x4_0000;
/// Parts that wait for the game, the reading going on once it takes them.
const PARTS_AHEAD: usize = 60;

/// Starts reading a film, whose parts come in the order they are shown and heard.
///
/// The thread ends with the film, or once nobody listens to it any more.
pub(super) fn read_film(library: Arc<ContentLibrary>, film: DefinitionId) -> io::Result<Receiver<FilmPart>> {
    let (sender, parts) = sync_channel(PARTS_AHEAD);
    let work = move || FilmThread::new(sender).run(&library, film);
    thread::Builder::new().name(THREAD_NAME.to_owned()).spawn(work)?;
    Ok(parts)
}

struct FilmThread {
    parts: SyncSender<FilmPart>,
    /// The sound, or nothing once it is known that it cannot be played.
    sound: Option<AdxFeed>,
    has_started: bool,
}

/// Nobody listens to the thread any more.
struct Forgotten;

impl FilmThread {
    fn new(parts: SyncSender<FilmPart>) -> Self {
        Self {
            parts,
            sound: Some(AdxFeed::default()),
            has_started: false,
        }
    }

    fn run(mut self, library: &ContentLibrary, film: DefinitionId) {
        let Err(error) = self.read(library, &film) else {
            return;
        };
        if self.has_started {
            let error = anyhow::Error::from(error);
            warn!(%film, "the film ends too early: {error:#}");
        } else {
            // Whoever has asked for the film may be gone.
            drop(self.parts.send(FilmPart::Failure(error)));
        }
    }

    fn read(&mut self, library: &ContentLibrary, film: &DefinitionId) -> Result<(), FilmOpeningError> {
        let definition = library.films.get(film);
        let definition = definition.ok_or_else(|| FilmOpeningError::Unknown { film: film.clone() })?;
        let file = library.assets.open(&definition.file)?;
        let mut reader = FilmReader::new(BufReader::with_capacity(READING_SIZE, file));
        while let Some(part) = reader.next_part()? {
            if self.give(part, &reader, film).is_err() {
                return Ok(());
            }
        }
        if self.has_started {
            Ok(())
        } else {
            Err(FilmError::Empty.into())
        }
    }

    fn give<Source: Read>(
        &mut self,
        part: capsule_film::FilmPart,
        reader: &FilmReader<Source>,
        film: &DefinitionId,
    ) -> Result<(), Forgotten> {
        let part = match part {
            capsule_film::FilmPart::Picture(picture) => {
                let Some(rate) = reader.rate() else {
                    return Ok(());
                };
                self.has_started = true;
                FilmPart::Picture {
                    picture: Arc::new(picture),
                    rate,
                }
            }
            capsule_film::FilmPart::Sound(bytes) => match self.decode(&bytes, film) {
                Some(sound) => FilmPart::Sound(sound),
                None => return Ok(()),
            },
        };
        self.parts.send(part).map_err(|_| Forgotten)
    }

    /// The frames some bytes of the sound complete, if any.
    fn decode(&mut self, bytes: &[u8], film: &DefinitionId) -> Option<SoundPart> {
        let feed = self.sound.as_mut()?;
        match feed.push(bytes) {
            Ok(frames) => {
                let header = feed.header()?;
                Some(SoundPart {
                    rate: header.rate,
                    is_mono: header.channels == 1,
                    frames,
                })
            }
            Err(error) => {
                let error = anyhow::Error::from(error);
                warn!(%film, "the film has no sound: {error:#}");
                self.sound = None;
                None
            }
        }
    }
}
