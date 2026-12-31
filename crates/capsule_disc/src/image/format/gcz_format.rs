use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;

use super::block_format::{Block, BlockFormat};
use super::storage::{Storage, check_length, read_at};
use crate::bytes::ByteView;
use crate::image::DiscImageError;

/// The first bytes of the file.
pub(super) const MARKER: [u8; 4] = [0x01, 0xc0, 0x0b, 0xb1];
const HEADER_SIZE: u64 = 0x20;
const STORED_SIZE_FIELD: usize = 0x08;
const SIZE_FIELD: usize = 0x10;
const BLOCK_SIZE_FIELD: usize = 0x18;
const BLOCK_COUNT_FIELD: usize = 0x1c;
/// Size of the position of a block.
const PLACE_SIZE: u64 = 8;
/// Size of the check of a block.
const CHECK_SIZE: u64 = 4;
/// Part of the position of a block that tells it is not compressed.
const PLAIN: u64 = 1 << 63;

/// An image whose blocks are compressed on their own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct GczFormat {
    size: u64,
    block_size: u64,
    /// Position of the first block in the file.
    blocks_offset: u64,
    /// Position of each block after the first one, then the end of the last one.
    places: Vec<u64>,
}

impl GczFormat {
    /// Reads where the blocks are.
    pub(super) fn open(storage: &mut dyn Storage) -> Result<Self, DiscImageError> {
        let header = read_at(storage, 0, HEADER_SIZE)?;
        let header = ByteView::new(&header);
        let block_size = u64::from(header.u32_little_endian(BLOCK_SIZE_FIELD)?);
        let count = u64::from(header.u32_little_endian(BLOCK_COUNT_FIELD)?);
        let stored_size = header.u64_little_endian(STORED_SIZE_FIELD)?;
        let blocks_offset = HEADER_SIZE + count * (PLACE_SIZE + CHECK_SIZE);
        check_length(storage, blocks_offset.saturating_add(stored_size))?;
        let table = read_at(storage, HEADER_SIZE, count * PLACE_SIZE)?;
        let table = ByteView::new(&table);
        let mut places = (0..count as usize)
            .map(|block| table.u64_little_endian(block * PLACE_SIZE as usize))
            .collect::<Result<Vec<_>, _>>()?;
        places.push(stored_size);
        Ok(Self {
            size: header.u64_little_endian(SIZE_FIELD)?,
            block_size,
            blocks_offset,
            places,
        })
    }
}

impl BlockFormat for GczFormat {
    fn size(&self) -> Option<u64> {
        Some(self.size)
    }

    fn block(&self, offset: u64) -> Option<Block> {
        let block = Block::regular(offset, self.block_size)?;
        (block.index + 1 < self.places.len()).then_some(block)
    }

    fn read(&self, storage: &mut dyn Storage, block: Block) -> Result<Vec<u8>, DiscImageError> {
        let damaged = || DiscImageError::DamagedBlock { block: block.index };
        let [place, end] = [block.index, block.index + 1].map(|index| self.places.get(index).copied());
        let (place, end) = place.zip(end).ok_or_else(damaged)?;
        let start = place & !PLAIN;
        let size = (end & !PLAIN).checked_sub(start).ok_or_else(damaged)?;
        if size > self.block_size {
            return Err(damaged());
        }
        let stored = read_at(storage, self.blocks_offset + start, size)?;
        if place & PLAIN != 0 {
            return Ok(stored);
        }
        decompress_to_vec_zlib_with_limit(&stored, self.block_size as usize).map_err(|_| damaged())
    }
}
