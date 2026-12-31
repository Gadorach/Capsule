use std::fmt::Debug;

use super::storage::Storage;
use crate::image::DiscImageError;

/// An image whose content is stored in blocks.
pub(super) trait BlockFormat: Send + Debug {
    /// Number of bytes of the content, or nothing when the image does not tell it.
    fn size(&self) -> Option<u64>;

    /// The block that has the byte at a position of the content, or nothing after the end.
    fn block(&self, offset: u64) -> Option<Block>;

    /// Reads the content of a block.
    fn read(&self, storage: &mut dyn Storage, block: Block) -> Result<Vec<u8>, DiscImageError>;
}

/// A part of the content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Block {
    /// Number of the block in the image.
    pub index: usize,
    /// Position of its first byte in the content.
    pub start: u64,
}

impl Block {
    /// The block that has a byte when all of them have the same size.
    pub(super) fn regular(offset: u64, size: u64) -> Option<Self> {
        let index = offset.checked_div(size)?;
        Some(Self {
            index: usize::try_from(index).ok()?,
            start: index * size,
        })
    }
}
