use capsule_disc::bytes::ByteView;

use super::AdxError;

const MARK: u16 = 0x8000;
const DATA_OFFSET_FIELD: usize = 0x02;
/// The data starts this many bytes after what the header says.
const DATA_OFFSET_BIAS: usize = 4;
const ENCODING_FIELD: usize = 0x04;
const BLOCK_SIZE_FIELD: usize = 0x05;
const BITS_FIELD: usize = 0x06;
const CHANNELS_FIELD: usize = 0x07;
const RATE_FIELD: usize = 0x08;
const FRAME_COUNT_FIELD: usize = 0x0c;
const CUTOFF_FIELD: usize = 0x10;
const REPEATS_FIELD: usize = 0x16;
const REPEAT_START_FIELD: usize = 0x1c;
const REPEAT_END_FIELD: usize = 0x24;
/// A header that ends before this has no part to repeat.
const REPEAT_FIELDS_END: usize = 0x30;
const REPEATS: u16 = 1;

const LINEAR_ENCODING: u8 = 3;
const SAMPLE_BITS: u8 = 4;
const MAXIMUM_CHANNELS: u8 = 2;

/// What an ADX file says about itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdxHeader {
    /// Position of the first block.
    pub data_offset: usize,
    /// Number of channels, one or two.
    pub channels: usize,
    /// Number of frames in a second.
    pub rate: u32,
    /// Number of frames.
    pub frame_count: u64,
    /// Frequency under which the encoder has removed everything, in hertz.
    pub cutoff: u16,
    /// First frame of the part to repeat, and the one after its last frame.
    pub repeat: Option<(u64, u64)>,
}

impl AdxHeader {
    /// Size of the block of a channel, in bytes.
    pub(super) const BLOCK_SIZE: usize = 18;

    /// Whether a file starts like an ADX one.
    pub(super) fn is_at_start(file: &[u8]) -> bool {
        ByteView::new(file).u16(0) == Ok(MARK)
    }

    /// Reads the header.
    ///
    /// # Errors
    /// Fails when the file is not ADX, or is written in an unusual way.
    pub fn parse(file: &[u8]) -> Result<Self, AdxError> {
        let view = ByteView::new(file);
        let mark = view.u16(0)?;
        if mark != MARK {
            return Err(AdxError::NotAdx { mark });
        }
        let encoding = view.u8(ENCODING_FIELD)?;
        let block_size = view.u8(BLOCK_SIZE_FIELD)?;
        let bits = view.u8(BITS_FIELD)?;
        if (encoding, usize::from(block_size), bits) != (LINEAR_ENCODING, Self::BLOCK_SIZE, SAMPLE_BITS) {
            return Err(AdxError::UnsupportedEncoding {
                encoding,
                block_size,
                bits,
            });
        }
        let channels = view.u8(CHANNELS_FIELD)?;
        if !(1..=MAXIMUM_CHANNELS).contains(&channels) {
            return Err(AdxError::UnsupportedChannels { count: channels });
        }
        let rate = view.u32(RATE_FIELD)?;
        if rate == 0 {
            return Err(AdxError::MissingRate);
        }
        let data_offset = usize::from(view.u16(DATA_OFFSET_FIELD)?) + DATA_OFFSET_BIAS;
        let has_repeat = data_offset >= REPEAT_FIELDS_END && view.u16(REPEATS_FIELD)? == REPEATS;
        let repeat = if has_repeat {
            let start = view.u32(REPEAT_START_FIELD)?;
            let end = view.u32(REPEAT_END_FIELD)?;
            Some((start.into(), end.into()))
        } else {
            None
        };
        Ok(Self {
            data_offset,
            channels: channels.into(),
            rate,
            frame_count: view.u32(FRAME_COUNT_FIELD)?.into(),
            cutoff: view.u16(CUTOFF_FIELD)?,
            repeat,
        })
    }
}
