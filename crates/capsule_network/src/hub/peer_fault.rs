use crate::exchange::InputBookError;

/// Why another computer is not listened to any more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PeerFault {
    /// It says something that has no meaning where it is.
    #[error("it says something out of place")]
    OutOfPlace,
    /// It talks without end.
    #[error("it talks too much")]
    Talkative,
    /// It goes on without waiting for the others.
    #[error("it does not wait for the others")]
    Ahead(#[from] InputBookError),
}
