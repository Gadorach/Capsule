use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use capsule_audio::stream::LiveSound;
use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_film::picture::{FilmPicture, PictureRate};

use super::FilmOpeningError;
use super::film_part::FilmPart;
use super::film_sound::FilmSound;
use super::film_thread::read_film;

/// Pictures that are kept at most while the sound that goes with the shown one is looked for.
const PICTURES_AHEAD: usize = 30;

/// Plays a film, tick after tick.
#[derive(Debug)]
pub struct FilmPlayer {
    parts: Receiver<FilmPart>,
    tick_rate: u32,
    /// Ticks since the first picture.
    tick: u64,
    rate: PictureRate,
    picture: Arc<FilmPicture>,
    /// Number of the picture that is shown.
    number: u64,
    /// The pictures after it that have been read.
    coming: VecDeque<Arc<FilmPicture>>,
    sound: Option<FilmSound>,
    /// The sound, until someone plays it.
    heard: Option<LiveSound>,
    /// Whether nothing more can be read.
    is_read: bool,
    is_over: bool,
}

impl FilmPlayer {
    /// Reads a film until it can show its first picture.
    ///
    /// # Errors
    /// Fails when the film does not exist or cannot be read.
    pub fn open(
        library: &Arc<ContentLibrary>,
        film: DefinitionId,
        tick_rate: u32,
    ) -> Result<Self, FilmOpeningError> {
        let parts = read_film(Arc::clone(library), film).map_err(FilmOpeningError::Thread)?;
        let mut first_sounds = Vec::new();
        let (picture, rate) = loop {
            match parts.recv() {
                Ok(FilmPart::Picture { picture, rate }) => break (picture, rate),
                Ok(FilmPart::Sound(part)) => first_sounds.push(part),
                Ok(FilmPart::Failure(error)) => return Err(error),
                Err(_) => return Err(FilmOpeningError::ReaderStopped),
            }
        };
        let mut player = Self {
            parts,
            tick_rate,
            tick: 0,
            rate,
            picture,
            number: 0,
            coming: VecDeque::new(),
            sound: None,
            heard: None,
            is_read: false,
            is_over: false,
        };
        for part in first_sounds {
            player.receive(FilmPart::Sound(part));
        }
        player.listen();
        Ok(player)
    }

    /// Goes to the next tick.
    pub fn advance(&mut self) {
        if self.is_over {
            return;
        }
        self.tick += 1;
        let wanted = self.rate.picture_at(self.tick, self.tick_rate);
        while self.number < wanted {
            match self.next_picture() {
                Some(picture) => {
                    self.picture = picture;
                    self.number += 1;
                }
                None => {
                    self.is_over = true;
                    self.sound = None;
                    return;
                }
            }
        }
        self.listen();
    }

    /// The picture to show, which is the last one once the film is over.
    pub const fn picture(&self) -> &Arc<FilmPicture> {
        &self.picture
    }

    /// Whether every picture has been shown.
    pub const fn is_over(&self) -> bool {
        self.is_over
    }

    /// Takes the sound, which is there once the film has some and goes on by itself.
    pub fn take_sound(&mut self) -> Option<LiveSound> {
        self.heard.take()
    }

    fn next_picture(&mut self) -> Option<Arc<FilmPicture>> {
        while self.coming.is_empty() && self.read_part() {}
        self.coming.pop_front()
    }

    /// Gives the speakers the sound of this tick, which the film may have a little after its picture.
    fn listen(&mut self) {
        let is_ready = |player: &Self| {
            let sound = player.sound.as_ref();
            sound.is_some_and(|sound| sound.is_ready(player.tick, player.tick_rate))
        };
        while !is_ready(self) && self.coming.len() < PICTURES_AHEAD && self.read_part() {}
        if let Some(sound) = &mut self.sound {
            sound.give(self.tick, self.tick_rate);
        }
    }

    /// Waits for the next part of the film, and tells whether there was one.
    fn read_part(&mut self) -> bool {
        if self.is_read {
            return false;
        }
        match self.parts.recv() {
            Ok(part) => self.receive(part),
            Err(_) => self.is_read = true,
        }
        !self.is_read
    }

    fn receive(&mut self, part: FilmPart) {
        match part {
            FilmPart::Picture { picture, .. } => self.coming.push_back(picture),
            FilmPart::Sound(part) => match &mut self.sound {
                Some(sound) => sound.add(part),
                None => {
                    let (sound, heard) = FilmSound::new(part, self.tick_rate);
                    self.sound = Some(sound);
                    self.heard = Some(heard);
                }
            },
            // Nothing fails any more once the first picture is there.
            FilmPart::Failure(_) => self.is_read = true,
        }
    }
}
