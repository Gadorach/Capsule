use std::sync::Arc;

use super::codes::PictureCodes;
use super::header::{LevelPrecision, PictureHeader, PictureKind, SequenceHeader};
use super::section_reader::{Section, SectionReader};
use super::slice::{SliceDecoder, SliceSource};
use super::{FilmFrame, PictureError};
use crate::picture::PictureRate;

/// Codes of the sections of a stream.
const PICTURE: u8 = 0x00;
const FIRST_SLICE: u8 = 0x01;
const LAST_SLICE: u8 = 0xaf;
const FREE: u8 = 0xb2;
const SEQUENCE: u8 = 0xb3;
/// What only the later standard has.
const EXTENSION: u8 = 0xb5;

/// Decodes the pictures of a stream that comes little by little.
#[derive(Debug)]
pub struct VideoDecoder {
    sections: SectionReader,
    codes: PictureCodes,
    sequence: Option<SequenceHeader>,
    precision: LevelPrecision,
    /// The picture that is being decoded.
    current: Option<(PictureHeader, FilmFrame)>,
    /// The last two pictures that others come from, the second one not having been given yet.
    before: Option<Arc<FilmFrame>>,
    after: Option<Arc<FilmFrame>>,
}

impl VideoDecoder {
    /// Starts at the beginning of a stream.
    #[must_use]
    pub fn new() -> Self {
        Self {
            sections: SectionReader::default(),
            codes: PictureCodes::new(),
            sequence: None,
            precision: LevelPrecision::default(),
            current: None,
            before: None,
            after: None,
        }
    }

    /// Adds the next bytes of the stream, cut anywhere.
    pub fn push(&mut self, bytes: &[u8]) {
        self.sections.push(bytes);
    }

    /// Tells that the stream has nothing more.
    pub const fn finish(&mut self) {
        self.sections.finish();
    }

    /// The rate of the pictures, once the stream has told it.
    #[must_use]
    pub fn rate(&self) -> Option<PictureRate> {
        self.sequence.as_ref().map(|sequence| sequence.rate)
    }

    /// The next picture to show, or nothing when more bytes are needed, or at the end of the stream.
    ///
    /// # Errors
    /// Fails when the stream is damaged or of another kind.
    pub fn next_frame(&mut self) -> Result<Option<Arc<FilmFrame>>, PictureError> {
        while let Some(section) = self.sections.next_section() {
            let shown = self.read(&section)?;
            if shown.is_some() {
                return Ok(shown);
            }
        }
        if !self.sections.is_finished() {
            return Ok(None);
        }
        let shown = self.complete();
        Ok(shown.or_else(|| self.after.take()))
    }

    /// Follows a section, and gives the picture to show if it makes one complete.
    fn read(&mut self, section: &Section) -> Result<Option<Arc<FilmFrame>>, PictureError> {
        let content = section.content();
        match section.code {
            slice @ FIRST_SLICE..=LAST_SLICE => {
                self.read_slice(usize::from(slice - FIRST_SLICE), content)?;
                return Ok(None);
            }
            FREE => {
                self.precision = LevelPrecision::find(content).unwrap_or(self.precision);
                return Ok(None);
            }
            EXTENSION => return Err(PictureError::UnsupportedVersion),
            _ => {}
        }
        let shown = self.complete();
        match section.code {
            SEQUENCE => self.sequence = Some(SequenceHeader::read(content)?),
            PICTURE => {
                let sequence = self.sequence.as_ref().ok_or(PictureError::UnknownSize)?;
                self.current = Some((PictureHeader::read(content)?, FilmFrame::new(sequence.size)));
            }
            _ => {}
        }
        Ok(shown)
    }

    fn read_slice(&mut self, row: usize, content: &[u8]) -> Result<(), PictureError> {
        let (Some(sequence), Some((picture, frame))) = (&self.sequence, &mut self.current) else {
            return Err(PictureError::UnknownSize);
        };
        let source = SliceSource {
            codes: &self.codes,
            sequence,
            picture,
            precision: self.precision,
            before: self.before.as_deref(),
            after: self.after.as_deref(),
        };
        SliceDecoder::new(source, content, frame).run(row)
    }

    /// Ends the picture that is being decoded, and gives the one to show now.
    ///
    /// A picture that others come from waits until those that come between are shown.
    fn complete(&mut self) -> Option<Arc<FilmFrame>> {
        let (picture, frame) = self.current.take()?;
        let frame = Arc::new(frame);
        match picture.kind {
            PictureKind::Bidirectional => Some(frame),
            PictureKind::Intra | PictureKind::Predicted => {
                self.before = self.after.replace(frame);
                self.before.clone()
            }
        }
    }
}

impl Default for VideoDecoder {
    fn default() -> Self {
        Self::new()
    }
}
