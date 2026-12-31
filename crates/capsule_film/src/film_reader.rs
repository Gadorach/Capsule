use std::io::Read;

use crate::FilmError;
use crate::picture::{FilmPicture, PictureRate};
use crate::stream::{PacketKind, ProgramStream};
use crate::video::VideoDecoder;

/// What comes next in a film.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilmPart {
    /// The next picture.
    Picture(FilmPicture),
    /// The next bytes of the file of the sound.
    Sound(Vec<u8>),
}

/// Reads a film from its beginning to its end.
#[derive(Debug)]
pub struct FilmReader<Source> {
    stream: ProgramStream<Source>,
    decoder: VideoDecoder,
    /// Whether the file has nothing more.
    is_read: bool,
}

impl<Source: Read> FilmReader<Source> {
    /// Starts at the beginning of a file.
    pub fn new(source: Source) -> Self {
        Self {
            stream: ProgramStream::new(source),
            decoder: VideoDecoder::new(),
            is_read: false,
        }
    }

    /// The rate of the pictures, known once one of them has been read.
    #[must_use]
    pub fn rate(&self) -> Option<PictureRate> {
        self.decoder.rate()
    }

    /// The next picture or the next part of the sound, or nothing at the end.
    ///
    /// The sound comes a little before the pictures it goes with.
    ///
    /// # Errors
    /// Fails when the file cannot be read or is damaged.
    pub fn next_part(&mut self) -> Result<Option<FilmPart>, FilmError> {
        loop {
            if let Some(frame) = self.decoder.next_frame()? {
                return Ok(Some(FilmPart::Picture(frame.as_ref().into())));
            }
            if self.is_read {
                return Ok(None);
            }
            match self.stream.next_packet()? {
                None => {
                    self.decoder.finish();
                    self.is_read = true;
                }
                Some(packet) => match packet.kind {
                    PacketKind::Pictures => self.decoder.push(&packet.content),
                    PacketKind::Sound => return Ok(Some(FilmPart::Sound(packet.content))),
                },
            }
        }
    }
}
