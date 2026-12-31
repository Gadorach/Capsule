use std::fs::File;
use std::io::{self, Cursor, Read};
use std::sync::Arc;

/// An open file of a folder of the content.
#[derive(Debug)]
pub enum ContentFile {
    /// On the disk.
    Disk(File),
    /// Only in memory.
    Memory(Cursor<Arc<[u8]>>),
}

impl Read for ContentFile {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Disk(file) => file.read(buffer),
            Self::Memory(content) => content.read(buffer),
        }
    }
}
