use capsule_content::library::VoiceLengths;
use capsule_network::room::Prize;
use serde::{Deserialize, Serialize};

/// What everybody plays with in a game, whatever each computer has of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomContent<Owner> {
    /// Edition of the game whose rules are those of everybody.
    pub edition: String,
    /// How long the voices last.
    pub voices: VoiceLengths,
    /// What the server gives to everybody.
    pub gifts: Vec<Prize>,
    /// What those who have started the game have won, each with who has won it, whose files come from the server.
    pub prizes: Vec<(Owner, Prize)>,
}
