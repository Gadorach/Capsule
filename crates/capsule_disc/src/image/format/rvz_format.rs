use std::io::Read;

use ruzstd::decoding::StreamingDecoder;

use super::block_format::{Block, BlockFormat};
use super::packing::unpack;
use super::storage::{Storage, check_length, read_at};
use crate::bytes::ByteView;
use crate::image::DiscImageError;

/// The first bytes of the file.
pub(super) const MARKER: [u8; 4] = *b"RVZ\x01";
/// Size of the two headers.
const HEADER_SIZE: u64 = 0x48 + 0xdc;
const SIZE_FIELD: usize = 0x24;
const STORED_SIZE_FIELD: usize = 0x2c;
const COMPRESSION_FIELD: usize = 0x4c;
const GROUP_SIZE_FIELD: usize = 0x54;
/// Position of the first bytes of the disc, which are not in the groups.
const BEGINNING_OFFSET: usize = 0x58;
const BEGINNING_SIZE: usize = 0x80;
const AREA_COUNT_FIELD: usize = 0xfc;
const AREAS_OFFSET_FIELD: usize = 0x100;
const AREAS_SIZE_FIELD: usize = 0x108;
const GROUP_COUNT_FIELD: usize = 0x10c;
const GROUPS_OFFSET_FIELD: usize = 0x110;
const GROUPS_SIZE_FIELD: usize = 0x118;

const AREA_SIZE: usize = 0x18;
const AREA_LENGTH_FIELD: usize = 0x08;
const AREA_FIRST_GROUP_FIELD: usize = 0x10;
/// The areas begin at a multiple of this size, whatever their record tells.
const AREA_ALIGNMENT: u64 = 0x8000;

const RECORD_SIZE: usize = 0x0c;
const RECORD_LENGTH_FIELD: usize = 0x04;
const RECORD_PACKED_FIELD: usize = 0x08;
/// Unit of the positions of the groups in the file.
const PLACE_UNIT: u64 = 4;
/// Part of the length of a group that tells it is compressed.
const COMPRESSED: u32 = 1 << 31;

/// How the groups are compressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Compression {
    None,
    Zstandard,
}

impl Compression {
    fn from_code(code: u32) -> Result<Self, DiscImageError> {
        let format = match code {
            0 => return Ok(Self::None),
            5 => return Ok(Self::Zstandard),
            2 => "RVZ (bzip2)",
            3 => "RVZ (LZMA)",
            4 => "RVZ (LZMA2)",
            _ => "RVZ",
        };
        Err(DiscImageError::UnsupportedFormat { format })
    }

    fn expand(self, stored: Vec<u8>) -> Option<Vec<u8>> {
        match self {
            Self::None => Some(stored),
            Self::Zstandard => {
                let mut content = Vec::new();
                let mut decoder = StreamingDecoder::new(stored.as_slice()).ok()?;
                decoder.read_to_end(&mut content).ok()?;
                Some(content)
            }
        }
    }
}

/// A part of the disc and the groups that have it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Area {
    start: u64,
    end: u64,
    first_group: usize,
}

/// Where a group is in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Group {
    place: u64,
    length: u64,
    is_compressed: bool,
    /// Size with its noise packed, or 0 when it is not.
    packed: usize,
}

/// An image whose groups are compressed, without the noise of the disc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RvzFormat {
    size: u64,
    compression: Compression,
    group_size: u64,
    beginning: Vec<u8>,
    areas: Vec<Area>,
    groups: Vec<Group>,
}

impl RvzFormat {
    /// Reads where the groups are.
    pub(super) fn open(storage: &mut dyn Storage) -> Result<Self, DiscImageError> {
        let header = read_at(storage, 0, HEADER_SIZE)?;
        let header = ByteView::new(&header);
        let compression = Compression::from_code(header.u32(COMPRESSION_FIELD)?)?;
        check_length(storage, header.u64(STORED_SIZE_FIELD)?)?;
        let mut table = |offset: usize, size: usize| {
            let stored = read_at(storage, header.u64(offset)?, u64::from(header.u32(size)?))?;
            let table = compression.expand(stored);
            table.ok_or(DiscImageError::DamagedBlock { block: 0 })
        };
        let areas = table(AREAS_OFFSET_FIELD, AREAS_SIZE_FIELD)?;
        let areas = ByteView::new(&areas);
        let groups = table(GROUPS_OFFSET_FIELD, GROUPS_SIZE_FIELD)?;
        let groups = ByteView::new(&groups);
        Ok(Self {
            size: header.u64(SIZE_FIELD)?,
            compression,
            group_size: u64::from(header.u32(GROUP_SIZE_FIELD)?),
            beginning: header.slice(BEGINNING_OFFSET, BEGINNING_SIZE)?.to_vec(),
            areas: (0..header.size(AREA_COUNT_FIELD)?)
                .map(|index| area(areas.tail(index * AREA_SIZE)?))
                .collect::<Result<_, _>>()?,
            groups: (0..header.size(GROUP_COUNT_FIELD)?)
                .map(|index| group(groups.tail(index * RECORD_SIZE)?))
                .collect::<Result<_, _>>()?,
        })
    }

    fn area(&self, offset: u64) -> Option<&Area> {
        let mut areas = self.areas.iter();
        areas.find(|area| (area.start..area.end).contains(&offset))
    }
}

fn area(record: ByteView) -> Result<Area, DiscImageError> {
    let start = record.u64(0)?;
    Ok(Area {
        start: start - start % AREA_ALIGNMENT,
        end: start.saturating_add(record.u64(AREA_LENGTH_FIELD)?),
        first_group: record.size(AREA_FIRST_GROUP_FIELD)?,
    })
}

fn group(record: ByteView) -> Result<Group, DiscImageError> {
    let length = record.u32(RECORD_LENGTH_FIELD)?;
    Ok(Group {
        place: u64::from(record.u32(0)?) * PLACE_UNIT,
        length: u64::from(length & !COMPRESSED),
        is_compressed: length & COMPRESSED != 0,
        packed: record.size(RECORD_PACKED_FIELD)?,
    })
}

impl BlockFormat for RvzFormat {
    fn size(&self) -> Option<u64> {
        Some(self.size)
    }

    fn block(&self, offset: u64) -> Option<Block> {
        let area = self.area(offset)?;
        let block = Block::regular(offset - area.start, self.group_size)?;
        Some(Block {
            index: area.first_group.checked_add(block.index)?,
            start: area.start + block.start,
        })
    }

    fn read(&self, storage: &mut dyn Storage, block: Block) -> Result<Vec<u8>, DiscImageError> {
        let damaged = || DiscImageError::DamagedBlock { block: block.index };
        let group = self.groups.get(block.index).ok_or_else(damaged)?;
        let end = self.area(block.start).ok_or_else(damaged)?.end;
        let size = (end - block.start).min(self.group_size) as usize;
        let mut content = if group.length == 0 {
            vec![0; size]
        } else {
            let mut content = read_at(storage, group.place, group.length)?;
            if group.is_compressed {
                content = self.compression.expand(content).ok_or_else(damaged)?;
            }
            if group.packed > 0 {
                content = unpack(ByteView::new(&content), block.start, size).map_err(|_| damaged())?;
            }
            content
        };
        if content.len() < size {
            return Err(damaged());
        }
        if block.start == 0 {
            let beginning = self.beginning.len().min(size);
            content[..beginning].copy_from_slice(&self.beginning[..beginning]);
        }
        Ok(content)
    }
}
