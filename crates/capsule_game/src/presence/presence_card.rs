use discord_rich_presence::activity::{Activity, Assets, Party, Secrets, Timestamps};
use serde_json::{Value, json};

use super::{CardParty, CardPicture};

/// Where Discord reads who can come into a party, and what means that nobody has to be let in.
const PARTY_FIELD: &str = "party";
const PRIVACY_FIELD: &str = "privacy";
const PUBLIC: u8 = 1;

/// What Discord shows of the game under its name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct PresenceCard {
    /// The two lines, if there is something to tell in them.
    pub(crate) lines: [Option<String>; 2],
    /// The large picture, if there is one.
    pub(crate) picture: Option<CardPicture>,
    /// The one in its corner, which Discord only shows with it.
    pub(crate) badge: Option<CardPicture>,
    /// Those who play together, if there are several or if others can come.
    pub(crate) party: Option<CardParty>,
    /// When the player has started, in seconds since 1970.
    pub(crate) start: i64,
}

impl PresenceCard {
    /// The same, as Discord knows it.
    ///
    /// # Errors
    /// Fails when it cannot be written.
    pub(super) fn activity(&self) -> serde_json::Result<Value> {
        let mut activity = Activity::new().timestamps(Timestamps::new().start(self.start));
        let [first, second] = &self.lines;
        if let Some(first) = first {
            activity = activity.details(first);
        }
        if let Some(second) = second {
            activity = activity.state(second);
        }
        let pass = self.party.as_ref().and_then(|party| party.pass);
        if let Some(party) = &self.party {
            activity = activity.party(Party::new().id(&party.name).size(party.size()));
        }
        if let Some(pass) = pass {
            activity = activity.secrets(Secrets::new().join(pass.written()));
        }
        if let Some(picture) = &self.picture {
            let assets = picture.large(Assets::new());
            activity = activity.assets(match &self.badge {
                Some(badge) => badge.small(assets),
                None => assets,
            });
        }
        let mut activity = serde_json::to_value(activity)?;
        if pass.is_some() {
            // Friends go into the party of a player without asking from inside the game too.
            activity[PARTY_FIELD][PRIVACY_FIELD] = json!(PUBLIC);
        }
        Ok(activity)
    }
}
