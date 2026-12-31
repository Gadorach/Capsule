use std::fmt::{self, Debug, Formatter};
use std::io::Cursor;
use std::sync::Arc;

use symphonia::core::codecs::audio::AudioDecoder;
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::units::Timestamp;
use symphonia::default::{get_codecs, get_probe};
use tracing::warn;

use super::MediaError;
use crate::stream::{Frame, Repeat, SoundStream};

/// Frames decoded before the part to repeat, because a Vorbis packet needs the one before it.
const LONGEST_PACKET: u64 = 8192;

/// Decodes a WAV, Ogg Vorbis, FLAC or MP3 file.
pub struct MediaStream {
    reader: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    rate: u32,
    channels: usize,
    /// First frame of the part to repeat, and the one after its last frame.
    repeat: Option<(u64, Option<u64>)>,
    /// The next frame to play.
    position: u64,
    /// Whether something has been played since the beginning or the last time the part was repeated.
    has_played: bool,
    /// Last packet, its channels one after the other for each frame.
    samples: Vec<f32>,
}

impl MediaStream {
    /// Opens a file.
    ///
    /// # Errors
    /// Fails when the file is damaged, of another kind, or without any sound.
    pub fn open(file: Arc<[u8]>, repeat: Option<Repeat>) -> Result<Self, MediaError> {
        let source = MediaSourceStream::new(Box::new(Cursor::new(file)), Default::default());
        let reader = get_probe().probe(
            &Default::default(),
            source,
            Default::default(),
            Default::default(),
        )?;
        let track = reader.default_track(TrackType::Audio);
        let track = track.ok_or(MediaError::MissingSound)?;
        let parameters = track.codec_params.as_ref().and_then(|codec| codec.audio());
        let parameters = parameters.ok_or(MediaError::MissingSound)?;
        let rate = parameters.sample_rate.filter(|rate| *rate > 0);
        let rate = rate.ok_or(MediaError::MissingRate)?;
        let channels = parameters.channels.as_ref();
        let channels = channels.map_or(1, |channels| channels.count().max(1));
        Ok(Self {
            decoder: get_codecs().make_audio_decoder(parameters, &Default::default())?,
            track: track.id,
            rate,
            channels,
            repeat: repeat.map(|repeat| repeat.frames(rate)),
            position: 0,
            has_played: false,
            samples: Vec::new(),
            reader,
        })
    }

    /// Decodes the next packet of the sound and gives its first frame, or nothing when there is none.
    fn read_packet(&mut self) -> Result<Option<u64>, Error> {
        while let Some(packet) = self.reader.next_packet()? {
            if packet.track_id != self.track {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(buffer) => buffer.copy_to_vec_interleaved(&mut self.samples),
                // The packets after a damaged one can be played.
                Err(Error::DecodeError(_)) => continue,
                Err(error) => return Err(error),
            }
            return Ok(Some(u64::try_from(packet.pts.get()).unwrap_or(0)));
        }
        Ok(None)
    }

    /// Goes back to the part to repeat.
    fn go_back(&mut self, start: u64) -> Result<(), Error> {
        let before = start.saturating_sub(LONGEST_PACKET);
        self.reader.seek(
            SeekMode::Accurate,
            SeekTo::Timestamp {
                ts: Timestamp::new(before.cast_signed()),
                track_id: self.track,
            },
        )?;
        self.decoder.reset();
        self.position = start;
        self.has_played = false;
        Ok(())
    }

    /// Adds the frames of the next packet that has some to play.
    fn advance(&mut self, frames: &mut Vec<Frame>) -> Result<(), Error> {
        let known = frames.len();
        while frames.len() == known {
            let end = self.repeat.and_then(|(_, end)| end);
            let is_at_end = end.is_some_and(|end| self.position >= end);
            let packet = if is_at_end { None } else { self.read_packet()? };
            let Some(first) = packet else {
                match self.repeat {
                    Some((start, _)) if self.has_played => self.go_back(start)?,
                    _ => return Ok(()),
                }
                continue;
            };
            let positions = first..end.unwrap_or(u64::MAX);
            for (position, channels) in positions.zip(self.samples.chunks_exact(self.channels)) {
                if position >= self.position {
                    frames.push([channels[0], channels[1.min(self.channels - 1)]]);
                    self.position = position + 1;
                    self.has_played = true;
                }
            }
        }
        Ok(())
    }
}

impl SoundStream for MediaStream {
    fn rate(&self) -> u32 {
        self.rate
    }

    fn is_mono(&self) -> bool {
        self.channels == 1
    }

    fn decode(&mut self, frames: &mut Vec<Frame>) {
        if let Err(error) = self.advance(frames) {
            warn!("a sound stops before its end: {error}");
        }
    }
}

impl Debug for MediaStream {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MediaStream")
            .field("rate", &self.rate)
            .field("channels", &self.channels)
            .field("repeat", &self.repeat)
            .field("position", &self.position)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use hound::{SampleFormat, WavSpec, WavWriter};

    use super::*;

    const RATE: u32 = 1000;

    /// A file whose sample `n` is worth `n`, with its opposite on the right.
    fn file(channels: u16, frames: i16) -> Arc<[u8]> {
        let mut file = Cursor::new(Vec::new());
        let format = WavSpec {
            channels,
            sample_rate: RATE,
            bits_per_sample: 16,
            sample_format: SampleFormat::Int,
        };
        let mut writer = WavWriter::new(&mut file, format).expect("a file");
        for sample in 0..frames {
            for side in 0..channels {
                let sample = if side == 0 { sample } else { -sample };
                writer.write_sample(sample).expect("a sample");
            }
        }
        writer.finalize().expect("a whole file");
        file.into_inner().into()
    }

    fn play(stream: &mut MediaStream, count: usize) -> Vec<[i32; 2]> {
        let mut frames = Vec::new();
        while frames.len() < count {
            let known = frames.len();
            stream.decode(&mut frames);
            if frames.len() == known {
                break;
            }
        }
        frames.truncate(count);
        let sample = |sample: f32| (sample * 32768.0).round() as i32;
        frames.iter().map(|frame| frame.map(sample)).collect()
    }

    #[test]
    fn each_side_has_its_channel() {
        let mut stream = MediaStream::open(file(2, 3000), None).expect("a stream");
        let frames = play(&mut stream, 5000);
        assert_eq!(frames.len(), 3000);
        assert_eq!(frames[2999], [2999, -2999]);
        assert!(!stream.is_mono());
    }

    #[test]
    fn both_sides_have_the_only_channel() {
        let mut stream = MediaStream::open(file(1, 10), None).expect("a stream");
        assert_eq!(play(&mut stream, 10)[9], [9, 9]);
        assert!(stream.is_mono());
    }

    #[test]
    fn a_part_is_repeated_exactly() {
        let repeat = Repeat {
            start: 9.5,
            end: Some(9.503),
        };
        let mut stream = MediaStream::open(file(1, 10_000), Some(repeat)).expect("a stream");
        let frames = play(&mut stream, 9_509);
        let lefts: Vec<_> = frames[9_498..].iter().map(|frame| frame[0]).collect();
        let expected = [9498, 9499, 9500, 9501, 9502, 9500, 9501, 9502, 9500, 9501, 9502];
        assert_eq!(lefts, expected);
    }

    #[test]
    fn a_part_after_the_end_does_not_last_forever() {
        let repeat = Repeat {
            start: 60.0,
            end: None,
        };
        let mut stream = MediaStream::open(file(1, 10), Some(repeat)).expect("a stream");
        assert_eq!(play(&mut stream, 100).len(), 10);
    }

    #[test]
    fn the_silence_of_an_mp3_file_is_played() {
        // A frame of layer III at 44100 Hz and 128 kbit/s, whose empty description means silence.
        const LENGTH: usize = 417;
        const HEADER: [u8; 4] = [0xff, 0xfb, 0x90, 0x00];
        let mut frame = vec![0; LENGTH];
        frame[..HEADER.len()].copy_from_slice(&HEADER);
        let mut stream = MediaStream::open(frame.repeat(20).into(), None).expect("a stream");
        assert_eq!((stream.rate(), stream.is_mono()), (44_100, false));
        assert_eq!(play(&mut stream, 10_000), vec![[0, 0]; 10_000]);
    }

    #[test]
    fn another_kind_of_file_is_an_error() {
        assert!(MediaStream::open(vec![0x55; 4096].into(), None).is_err());
    }
}
