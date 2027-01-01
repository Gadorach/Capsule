use serde::Serialize;
use serde::de::DeserializeOwned;

use super::MessageError;

/// Something that goes from one computer to another.
pub trait WireMessage: Serialize + DeserializeOwned {
    /// Most bytes of a message of this kind.
    const LONGEST: usize;

    /// Most bytes of this very message, which is less than the most of its kind for all those that carry little.
    fn longest(&self) -> usize {
        Self::LONGEST
    }
}

/// The bytes of a message.
///
/// # Errors
/// Fails when the message is too long.
pub fn written<Message: WireMessage>(message: &Message) -> Result<Vec<u8>, MessageError> {
    let bytes = postcard::to_allocvec(message).map_err(MessageError::Unreadable)?;
    check(bytes.len(), message.longest())?;
    Ok(bytes)
}

/// The message that some bytes are.
///
/// # Errors
/// Fails when the bytes are too many, or when they are not a message.
pub fn read<Message: WireMessage>(bytes: &[u8]) -> Result<Message, MessageError> {
    check(bytes.len(), Message::LONGEST)?;
    let message: Message = postcard::from_bytes(bytes).map_err(MessageError::Unreadable)?;
    check(bytes.len(), message.longest())?;
    Ok(message)
}

pub(super) const fn check(length: usize, longest: usize) -> Result<(), MessageError> {
    if length > longest {
        return Err(MessageError::TooLong { length, longest });
    }
    Ok(())
}
