use capsule_disc::bytes::{ByteView, OutOfBounds};

const OFFSET_FIELD: usize = 0x00;
const RATE_FIELD: usize = 0x0c;
const REPEATS_FIELD: usize = 0x10;
const REPEAT_START_FIELD: usize = 0x14;
const LAST_FIELD: usize = 0x18;
const FIRST_FIELD: usize = 0x1c;
const FILTERS_FIELD: usize = 0x20;
const HISTORY_FIELD: usize = 0x44;
const REPEAT_HISTORY_FIELD: usize = 0x4a;

/// Number of filters a sound chooses from.
pub(super) const FILTER_COUNT: usize = 8;

/// How a sound of a bank is written.
///
/// Its positions count half-bytes from its first byte, the headers of the blocks included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SampleInformation {
    /// Position of its first byte in the file of the samples.
    pub(super) offset: usize,
    /// Number of samples in a second.
    pub(super) rate: u32,
    /// Position of its first sample.
    pub(super) first: usize,
    /// Position of its last sample.
    pub(super) last: usize,
    /// Position of the sample that follows the last one, or nothing when the sound ends there.
    pub(super) repeat_start: Option<usize>,
    /// How much a sample depends on the two before it.
    pub(super) filters: [[i16; 2]; FILTER_COUNT],
    /// The two samples before the first one, the nearest first.
    pub(super) history: [i16; 2],
    /// The two samples before the repeated part.
    pub(super) repeat_history: [i16; 2],
}

impl SampleInformation {
    /// Size of the record of a sound.
    pub(super) const SIZE: usize = 100;

    pub(super) fn read(record: ByteView<'_>) -> Result<Self, OutOfBounds> {
        let pair = |offset: usize| -> Result<[i16; 2], OutOfBounds> {
            Ok([record.i16(offset)?, record.i16(offset + size_of::<i16>())?])
        };
        let mut filters = [[0; 2]; FILTER_COUNT];
        for (index, filter) in filters.iter_mut().enumerate() {
            *filter = pair(FILTERS_FIELD + index * size_of::<[i16; 2]>())?;
        }
        let repeats = record.u16(REPEATS_FIELD)? != 0;
        let repeat_start = record.size(REPEAT_START_FIELD)?;
        Ok(Self {
            offset: record.size(OFFSET_FIELD)?,
            rate: record.u32(RATE_FIELD)?,
            first: record.size(FIRST_FIELD)?,
            last: record.size(LAST_FIELD)?,
            repeat_start: repeats.then_some(repeat_start),
            filters,
            history: pair(HISTORY_FIELD)?,
            repeat_history: pair(REPEAT_HISTORY_FIELD)?,
        })
    }
}
