use capsule_network::account::{Password, PlayerName};
use capsule_network::friend::FriendTie;
use rhai::Dynamic;
use serde::Serialize;

use super::{ReportedParty, ReportedServer};

/// What the screens know of the player online.
#[derive(Debug, Clone, Serialize)]
pub(super) struct DeskReport {
    /// Where the player is: `no_relay`, `signed_out`, `connecting`, `resting` until another try, `offline` until the player asks, or `online`.
    pub(super) step: &'static str,
    /// The name of the account, once there is one.
    pub(super) name: Option<String>,
    /// Everybody in the list of the player, those who wait for an answer first, then those who are online.
    pub(super) friends: Vec<ReportedFriend>,
    /// Everybody in the party of the player, who is alone in it at first.
    pub(super) party: Vec<ReportedMember>,
    /// Rank of the player in the party, whose first one chooses what is played.
    pub(super) own: usize,
    /// Whether everybody waits to play.
    pub(super) is_ready: bool,
    /// Whether a game goes on that the player can come into.
    pub(super) is_open: bool,
    /// Whether everybody may come into the party, and not only the friends of those who are there.
    pub(super) is_public: bool,
    /// The parties that everybody may come into, the newest first, or nothing as long as no server has told them.
    pub(super) parties: Option<Vec<ReportedParty>>,
    /// Whether the party is about to play.
    pub(super) is_starting: bool,
    /// What a server knows of the player, or nothing when none keeps the accounts.
    pub(super) server: Option<ReportedServer>,
    /// Why the last thing the player has asked for is not done.
    pub(super) trouble: Option<ReportedTrouble>,
    /// Fewest characters of a name.
    pub(super) shortest_name: usize,
    /// Most characters of a name.
    pub(super) longest_name: usize,
    /// Fewest characters of a password.
    pub(super) shortest_password: usize,
    /// Most characters of a password.
    pub(super) longest_password: usize,
}

/// Another player, as the player sees them in their list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct ReportedFriend {
    /// The name.
    pub(super) name: String,
    /// `friend`, `asked` when they have not answered yet, or `asks` when the player has not.
    pub(super) tie: FriendTie,
    /// Whether they wait for the player in their party.
    pub(super) has_invited: bool,
    /// Whether they are online.
    pub(super) is_online: bool,
    /// What they do, in the language of the player.
    pub(super) activity: String,
    /// How many are in their party.
    pub(super) party: usize,
    /// Whether they are in the party of the player.
    pub(super) is_together: bool,
}

/// Somebody of the party.
#[derive(Debug, Clone, Serialize)]
pub(super) struct ReportedMember {
    /// The name.
    pub(super) name: String,
    /// `away`, `ready` or `playing`.
    pub(super) state: &'static str,
    /// What they show the others, or nothing.
    pub(super) note: Dynamic,
    /// Milliseconds that a message takes to go from them to whoever keeps the party and back, once it is known.
    pub(super) trip: Option<u16>,
}

/// Why something is not done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct ReportedTrouble {
    /// Name of the reason.
    pub(super) reason: &'static str,
}

impl DeskReport {
    /// The player knows nobody.
    pub(super) const fn new(step: &'static str) -> Self {
        Self {
            step,
            name: None,
            friends: Vec::new(),
            party: Vec::new(),
            own: 0,
            is_ready: false,
            is_open: false,
            is_public: false,
            parties: None,
            is_starting: false,
            server: None,
            trouble: None,
            shortest_name: PlayerName::SHORTEST,
            longest_name: PlayerName::LONGEST,
            shortest_password: Password::SHORTEST,
            longest_password: Password::LONGEST,
        }
    }
}
