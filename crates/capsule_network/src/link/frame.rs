use iroh::endpoint::{ReadExactError, RecvStream, SendStream, WriteError};

/// Bytes that tell how long a message is.
const LENGTH_BYTES: usize = size_of::<u32>();

/// Nothing else can be read from a computer.
#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    /// It says nothing more.
    #[error("nothing more is said")]
    Over(#[from] ReadExactError),
    /// A message is longer than any of them.
    #[error("a message of {length} bytes comes, and at most {longest} are allowed")]
    TooLong {
        /// Its number of bytes.
        length: usize,
        /// The most that are allowed.
        longest: usize,
    },
}

/// Writes the bytes of a message after their number.
///
/// # Errors
/// Fails when nothing can be written any more.
pub async fn write_frame(sending: &mut SendStream, bytes: &[u8]) -> Result<(), WriteError> {
    let length = u32::try_from(bytes.len()).unwrap_or(u32::MAX).to_le_bytes();
    sending.write_all(&length).await?;
    sending.write_all(bytes).await
}

/// Reads the bytes of the next message.
///
/// # Errors
/// Fails when there is none, or when it is too long.
pub async fn read_frame(receiving: &mut RecvStream, longest: usize) -> Result<Vec<u8>, FrameError> {
    let mut length = [0; LENGTH_BYTES];
    receiving.read_exact(&mut length).await?;
    let length = usize::try_from(u32::from_le_bytes(length)).unwrap_or(usize::MAX);
    if length > longest {
        return Err(FrameError::TooLong { length, longest });
    }
    let mut bytes = vec![0; length];
    receiving.read_exact(&mut bytes).await?;
    Ok(bytes)
}
