use std::fs::File;
use std::io::{self, Read as _, Seek as _, SeekFrom};
use std::path::Path;

use tokio::task::spawn_blocking;

/// Bytes that are read at once.
const PIECE: usize = 128 * 1024;

/// The bytes of a file, one piece after the other.
///
/// The disc is read apart, so that the players never wait for it.
#[derive(Debug)]
pub struct FilePieces(Option<File>);

impl FilePieces {
    /// Reads a file from one of its bytes on.
    pub fn open(path: &Path, from: u64) -> io::Result<Self> {
        let mut file = File::open(path)?;
        file.seek(SeekFrom::Start(from))?;
        Ok(Self(Some(file)))
    }

    /// The next piece, or nothing once there is none left.
    pub async fn next(&mut self) -> io::Result<Option<Vec<u8>>> {
        let Some(mut file) = self.0.take() else {
            return Ok(None);
        };
        let read = spawn_blocking(move || {
            let mut piece = vec![0; PIECE];
            let count = file.read(&mut piece)?;
            piece.truncate(count);
            Ok::<_, io::Error>((file, piece))
        });
        let (file, piece) = read.await.map_err(io::Error::other)??;
        if piece.is_empty() {
            return Ok(None);
        }
        self.0 = Some(file);
        Ok(Some(piece))
    }
}
