use super::LinkError;
use crate::message::SignInRefusal;

/// Why a player is not online any more.
#[derive(Debug)]
pub enum LinkEnd {
    /// The computer cannot use the account, or not any more.
    TurnedAway(SignInRefusal),
    /// Nothing has ever answered.
    Unreachable(LinkError),
    /// Nothing answers any more.
    Lost(LinkError),
}
