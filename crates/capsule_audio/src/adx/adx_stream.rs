use std::sync::Arc;

use super::adx_decoder::{AdxDecoder, BLOCK_SAMPLES, History};
use super::{AdxError, AdxHeader};
use crate::stream::{Frame, Repeat, SoundStream};

/// Decodes an ADX file.
#[derive(Debug)]
pub struct AdxStream {
    file: Arc<[u8]>,
    header: AdxHeader,
    decoder: AdxDecoder,
    /// The next frame.
    position: u64,
    /// Samples before the part to repeat, known once it has started.
    history_at_repeat: History,
}

impl AdxStream {
    /// Whether a file looks like an ADX one.
    #[must_use]
    pub fn recognises(file: &[u8]) -> bool {
        AdxHeader::is_at_start(file)
    }

    /// Opens a file, which repeats the part it names unless another one is given.
    ///
    /// # Errors
    /// Fails when the file is damaged or written in an unusual way.
    pub fn open(file: Arc<[u8]>, repeat: Option<Repeat>) -> Result<Self, AdxError> {
        let mut header = AdxHeader::parse(&file)?;
        let block_size = AdxHeader::BLOCK_SIZE * header.channels;
        let blocks = file.len().saturating_sub(header.data_offset) / block_size;
        header.frame_count = header.frame_count.min((blocks * BLOCK_SAMPLES) as u64);
        if let Some(repeat) = repeat {
            let (start, end) = repeat.frames(header.rate);
            header.repeat = Some((start, end.unwrap_or(header.frame_count)));
        }
        let is_playable = |(start, end): &(u64, u64)| start < end && *end <= header.frame_count;
        header.repeat = header.repeat.filter(is_playable);
        Ok(Self {
            decoder: AdxDecoder::new(&header),
            file,
            header,
            position: 0,
            history_at_repeat: History::default(),
        })
    }

    /// What the file says about itself, the part to repeat being the one that is played.
    #[must_use]
    pub const fn header(&self) -> &AdxHeader {
        &self.header
    }

    /// Decodes the frame at the current position.
    fn frame(&mut self) -> Frame {
        let position = self.position as usize;
        let group_size = AdxHeader::BLOCK_SIZE * self.header.channels;
        let start = self.header.data_offset + position / BLOCK_SAMPLES * group_size;
        let blocks = &self.file[start..start + group_size];
        self.decoder.frame(blocks, position % BLOCK_SAMPLES)
    }
}

impl SoundStream for AdxStream {
    fn rate(&self) -> u32 {
        self.header.rate
    }

    fn is_mono(&self) -> bool {
        self.header.channels == 1
    }

    fn decode(&mut self, frames: &mut Vec<Frame>) {
        for _ in 0..BLOCK_SAMPLES {
            if let Some((start, end)) = self.header.repeat {
                if self.position == start {
                    self.history_at_repeat = self.decoder.history;
                } else if self.position == end {
                    self.position = start;
                    self.decoder.history = self.history_at_repeat;
                }
            }
            if self.position >= self.header.frame_count {
                return;
            }
            let frame = self.frame();
            frames.push(frame);
            self.position += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adx::adx_decoder::SAMPLE_MAXIMUM;

    /// A file of one channel with a block for each scale, all its samples being the same code.
    fn file(scales: &[u16], code: u8, repeat: Option<(u32, u32)>) -> Arc<[u8]> {
        let mut file = vec![0; 0x34];
        file[..8].copy_from_slice(&[0x80, 0, 0, 0x30, 3, 18, 4, 1]);
        file[0x08..0x0c].copy_from_slice(&32_000_u32.to_be_bytes());
        file[0x0c..0x10].copy_from_slice(&(scales.len() as u32 * 32).to_be_bytes());
        if let Some((start, end)) = repeat {
            file[0x16..0x18].copy_from_slice(&1_u16.to_be_bytes());
            file[0x1c..0x20].copy_from_slice(&start.to_be_bytes());
            file[0x24..0x28].copy_from_slice(&end.to_be_bytes());
        }
        for scale in scales {
            file.extend(scale.to_be_bytes());
            file.extend([code << 4 | code; 16]);
        }
        file.into()
    }

    fn play(stream: &mut AdxStream, count: usize) -> Vec<i32> {
        let mut frames = Vec::new();
        while frames.len() < count {
            let known = frames.len();
            stream.decode(&mut frames);
            if frames.len() == known {
                break;
            }
        }
        frames.truncate(count);
        frames
            .iter()
            .map(|frame| (frame[0] * SAMPLE_MAXIMUM) as i32)
            .collect()
    }

    #[test]
    fn a_sample_adds_to_what_those_before_predict() {
        let mut stream = AdxStream::open(file(&[99], 1, None), None).expect("a stream");
        let samples = play(&mut stream, 3);
        // Without any cutoff, a sample goes on from the last two in a straight line.
        assert_eq!(samples, [100, 300, 600]);
    }

    #[test]
    fn a_file_ends_after_its_last_frame() {
        let mut stream = AdxStream::open(file(&[0, 0], 1, None), None).expect("a stream");
        assert_eq!(play(&mut stream, 100).len(), 64);
    }

    #[test]
    fn the_repeated_part_is_the_same_each_time() {
        let mut stream = AdxStream::open(file(&[3, 1, 2], 0xf, Some((32, 70))), None).expect("a stream");
        let samples = play(&mut stream, 70 + 2 * 38);
        assert_eq!(samples[32..70], samples[70..108]);
        assert_eq!(samples[32..70], samples[108..146]);
    }

    #[test]
    fn a_given_part_replaces_the_one_of_the_file() {
        let repeat = Repeat {
            start: 0.001,
            end: None,
        };
        let stream = AdxStream::open(file(&[0, 0], 1, Some((0, 8))), Some(repeat)).expect("a stream");
        assert_eq!(stream.header().repeat, Some((32, 64)));
    }

    #[test]
    fn a_file_cut_short_plays_what_it_has() {
        let whole = file(&[0, 0, 0], 1, None);
        let cut: Arc<[u8]> = whole[..whole.len() - 20].into();
        let mut stream = AdxStream::open(cut, None).expect("a stream");
        assert_eq!(play(&mut stream, 100).len(), 32);
    }
}
