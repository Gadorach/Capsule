/// A message cannot be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MessageError {
    /// It is longer than any message of its kind.
    #[error("a message has {length} bytes, and at most {longest} are allowed")]
    TooLong {
        /// Its number of bytes.
        length: usize,
        /// The most that are allowed.
        longest: usize,
    },
    /// It does not have the shape of a message.
    #[error("a message cannot be read")]
    Unreadable(#[source] postcard::Error),
}
