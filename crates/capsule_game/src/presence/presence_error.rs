use thiserror::Error;

/// Why Discord does not show what the player does.
#[derive(Debug, Error)]
pub(super) enum PresenceError {
    /// Discord is not there, or does not know the application.
    #[error("Discord does not answer")]
    Silent(#[from] discord_rich_presence::error::Error),
    /// Discord has gone.
    #[error("Discord has gone")]
    Closed,
    /// What is told cannot be written.
    #[error("what Discord is told cannot be written")]
    Unwritten(#[from] serde_json::Error),
    /// Discord has answered that it cannot show it.
    #[error("Discord refuses it: {reason}")]
    Refused {
        /// The reason, as Discord tells it.
        reason: String,
    },
}
