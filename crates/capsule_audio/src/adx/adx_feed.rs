use super::adx_decoder::{AdxDecoder, BLOCK_SAMPLES};
use super::{AdxError, AdxHeader};
use crate::stream::Frame;

/// Decodes an ADX file whose bytes come little by little.
#[derive(Debug, Default)]
pub struct AdxFeed {
    /// Bytes that are not decoded yet.
    waiting: Vec<u8>,
    playing: Option<Playing>,
}

/// What is known once the beginning of the file is there.
#[derive(Debug)]
struct Playing {
    header: AdxHeader,
    decoder: AdxDecoder,
    /// Frames that are not decoded yet.
    left: usize,
}

impl AdxFeed {
    /// What the file says about itself, once its beginning is there.
    #[must_use]
    pub fn header(&self) -> Option<&AdxHeader> {
        self.playing.as_ref().map(|playing| &playing.header)
    }

    /// Adds the next bytes of the file, and gives the frames they complete.
    ///
    /// # Errors
    /// Fails when the file is written in an unusual way.
    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<Frame>, AdxError> {
        self.waiting.extend_from_slice(bytes);
        let playing = match &mut self.playing {
            Some(playing) => playing,
            None => {
                let header = match AdxHeader::parse(&self.waiting) {
                    Ok(header) if self.waiting.len() >= header.data_offset => header,
                    Ok(_) | Err(AdxError::Truncated(_)) => return Ok(Vec::new()),
                    Err(error) => return Err(error),
                };
                self.waiting.drain(..header.data_offset);
                self.playing.insert(Playing {
                    decoder: AdxDecoder::new(&header),
                    left: usize::try_from(header.frame_count).unwrap_or(usize::MAX),
                    header,
                })
            }
        };
        let group_size = AdxHeader::BLOCK_SIZE * playing.header.channels;
        let groups = self.waiting.chunks_exact(group_size);
        let used = groups.len() * group_size;
        let mut frames = Vec::with_capacity(groups.len() * BLOCK_SAMPLES);
        for blocks in groups {
            let count = playing.left.min(BLOCK_SAMPLES);
            frames.extend((0..count).map(|index| playing.decoder.frame(blocks, index)));
            playing.left -= count;
        }
        self.waiting.drain(..used);
        Ok(frames)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::adx::AdxStream;
    use crate::stream::SoundStream;

    /// A file of two channels with 70 frames, its last block being cut short.
    fn file() -> Vec<u8> {
        let mut file = vec![0; 0x34];
        file[..8].copy_from_slice(&[0x80, 0, 0, 0x30, 3, 18, 4, 2]);
        file[0x08..0x0c].copy_from_slice(&44_100_u32.to_be_bytes());
        file[0x0c..0x10].copy_from_slice(&70_u32.to_be_bytes());
        for block in 0..6_u8 {
            file.extend([0, block * 9]);
            file.extend([block.wrapping_mul(0x37); 16]);
        }
        file
    }

    #[test]
    fn a_file_in_parts_is_decoded_like_a_whole_one() {
        let file = file();
        let mut whole = Vec::new();
        let mut stream = AdxStream::open(Arc::from(file.as_slice()), None).expect("a stream");
        for _ in 0..4 {
            stream.decode(&mut whole);
        }
        assert_eq!(whole.len(), 70);
        for size in [1, 7, 50, 1000] {
            let mut feed = AdxFeed::default();
            assert!(feed.header().is_none());
            let parts = file.chunks(size);
            let frames: Vec<_> = parts.flat_map(|part| feed.push(part).expect("frames")).collect();
            assert_eq!(frames, whole, "{size}");
            assert_eq!(feed.header().map(|header| header.rate), Some(44_100));
        }
    }

    #[test]
    fn another_file_is_refused() {
        let error = AdxFeed::default().push(b"RIFF").expect_err("a refusal");
        assert!(matches!(error, AdxError::NotAdx { .. }));
    }
}
