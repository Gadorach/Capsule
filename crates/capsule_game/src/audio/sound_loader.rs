use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use capsule_audio::bank::{BankError, SampleBank};
use capsule_audio::mixer::PendingSound;
use capsule_audio::stream::{RecordingError, Repeat, SoundStream, open_recording};
use capsule_content::asset::{AssetError, AssetName, AssetReference};
use capsule_content::definition::audio::{RepeatedPart, SoundLayer};
use capsule_content::library::ContentLibrary;
use thiserror::Error;
use tracing::warn;

const THREAD_NAME: &str = "sounds";

/// Reads sounds without making the game wait.
#[derive(Debug)]
pub(super) struct SoundLoader {
    queue: Sender<LoadOrder>,
}

/// Why a sound cannot be played.
#[derive(Debug, Error)]
enum LoadError {
    /// The file cannot be read.
    #[error(transparent)]
    Asset(#[from] AssetError),
    /// The file of the player cannot be read.
    #[error("cannot read the file")]
    Unreadable(#[from] io::Error),
    /// The file holds nothing that can be played.
    #[error(transparent)]
    Recording(#[from] RecordingError),
    /// The bank does not have the sound.
    #[error(transparent)]
    Bank(#[from] BankError),
}

/// What a sound is read from.
#[derive(Debug)]
enum SoundFile {
    /// A long recording, read again each time.
    Recording {
        file: AssetName,
        repeats: Option<RepeatedPart>,
    },
    /// A piece of music of the player, which plays again and again.
    PlayerMusic(PathBuf),
    /// A short sound, which stays in memory.
    Short(AssetName),
    /// One of the sounds of a bank, which stays in memory.
    Banked { file: AssetName, bank: AssetReference },
}

#[derive(Debug)]
struct LoadOrder {
    file: SoundFile,
    reply: Sender<Box<dyn SoundStream>>,
}

impl SoundLoader {
    /// Starts reading, the banks of the short sounds coming first so that these start at once.
    ///
    /// # Errors
    /// Fails when the system refuses another thread.
    pub(super) fn new(library: Arc<ContentLibrary>) -> io::Result<Self> {
        let (queue, orders) = channel();
        let mut worker = LoadWorker {
            library,
            files: HashMap::new(),
            banks: HashMap::new(),
        };
        thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || worker.run(&orders))?;
        Ok(Self { queue })
    }

    /// Reads a long recording.
    pub(super) fn recording(&self, file: &AssetName, repeats: Option<RepeatedPart>) -> PendingSound {
        self.load(SoundFile::Recording {
            file: file.clone(),
            repeats,
        })
    }

    /// Reads a piece of music of the player.
    pub(super) fn player_music(&self, file: PathBuf) -> PendingSound {
        self.load(SoundFile::PlayerMusic(file))
    }

    /// Reads one of the files of a short sound.
    pub(super) fn layer(&self, layer: &SoundLayer) -> PendingSound {
        let file = layer.file.clone();
        self.load(match layer.bank.clone() {
            Some(bank) => SoundFile::Banked { file, bank },
            None => SoundFile::Short(file),
        })
    }

    fn load(&self, file: SoundFile) -> PendingSound {
        let (reply, sound) = PendingSound::new();
        // Without its thread, the loader drops the order and the sound counts as lost.
        drop(self.queue.send(LoadOrder { file, reply }));
        sound
    }
}

/// Reads the sounds in a thread of its own.
struct LoadWorker {
    library: Arc<ContentLibrary>,
    files: HashMap<AssetName, Arc<[u8]>>,
    /// Banks, by the files of their recordings and of their description.
    banks: HashMap<(AssetName, AssetName), SampleBank>,
}

impl LoadWorker {
    fn run(&mut self, orders: &Receiver<LoadOrder>) {
        let library = Arc::clone(&self.library);
        for layer in library.sounds.values().flat_map(|sound| &sound.layers) {
            if let Some(bank) = &layer.bank
                && let Err(error) = self.bank(&layer.file, &bank.file)
            {
                report(layer.file.as_str(), error);
            }
        }
        for LoadOrder { file, reply } in orders {
            let name = match &file {
                SoundFile::Recording { file, .. }
                | SoundFile::Short(file)
                | SoundFile::Banked { file, .. } => file.to_string(),
                SoundFile::PlayerMusic(file) => file.display().to_string(),
            };
            match self.open(file) {
                // Nobody waits for a sound that has been replaced.
                Ok(stream) => drop(reply.send(stream)),
                Err(error) => report(&name, error),
            }
        }
    }

    fn open(&mut self, file: SoundFile) -> Result<Box<dyn SoundStream>, LoadError> {
        match file {
            SoundFile::Recording { file, repeats } => {
                let repeats = repeats.map(|part| Repeat {
                    start: part.start,
                    end: part.end,
                });
                let file = read(&self.library, &file)?;
                Ok(open_recording(file, repeats)?)
            }
            SoundFile::PlayerMusic(file) => {
                let whole = Repeat {
                    start: 0.0,
                    end: None,
                };
                Ok(open_recording(fs::read(file)?.into(), Some(whole))?)
            }
            SoundFile::Short(file) => {
                let bytes = match self.files.entry(file) {
                    Entry::Occupied(known) => Arc::clone(known.get()),
                    Entry::Vacant(place) => {
                        let bytes = read(&self.library, place.key())?;
                        Arc::clone(place.insert(bytes))
                    }
                };
                Ok(open_recording(bytes, None)?)
            }
            SoundFile::Banked { file, bank } => {
                let position = bank.entry.unwrap_or_default();
                Ok(Box::new(self.bank(&file, &bank.file)?.open(position)?))
            }
        }
    }

    fn bank(&mut self, file: &AssetName, description: &AssetName) -> Result<&SampleBank, LoadError> {
        match self.banks.entry((file.clone(), description.clone())) {
            Entry::Occupied(known) => Ok(known.into_mut()),
            Entry::Vacant(place) => {
                let recordings = read(&self.library, file)?;
                let description = read(&self.library, description)?;
                Ok(place.insert(SampleBank::parse(&description, recordings)?))
            }
        }
    }
}

fn read(library: &ContentLibrary, file: &AssetName) -> Result<Arc<[u8]>, AssetError> {
    let asset = AssetReference::whole(file.clone());
    Ok(library.assets.read(&asset)?.into())
}

fn report(file: &str, error: LoadError) {
    let error = anyhow::Error::from(error);
    warn!("the sound `{file}` cannot be heard: {error:#}");
}
