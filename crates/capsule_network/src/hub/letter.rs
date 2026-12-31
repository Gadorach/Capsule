use crate::account::PublicKey;
use crate::message::PeerMessage;

/// A message, and who it is for.
pub type Letter = (PublicKey, PeerMessage);
