use capsule_content::definition::audio::SoundName;
use capsule_content::definition::battle::BattlePlan;
use capsule_content::definition::common::DefinitionId;
use capsule_screen::input::{PortNames, ScreenPorts};
use capsule_screen::player::{ScreenClock, ScreenOpening};
use capsule_screen::saved::SavedSlots;
use rhai::{Dynamic, Map};
use serde::{Deserialize, Serialize};

use super::session_digest::SessionDigest;

/// The game right before a screen opens, from which another computer goes on as this one does.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionPast {
    /// The screen.
    pub screen: DefinitionId,
    /// What it is given.
    pub(super) arguments: Dynamic,
    /// The battle under it, if there is one.
    pub(super) battle: Option<Box<BattlePlan>>,
    /// What the players hold down.
    pub(super) held: ScreenPorts,
    /// What everybody has brought, as it is by then.
    pub(super) saved: SavedSlots,
    /// Those who play.
    pub(super) names: PortNames,
    /// What the luck of the screen comes from.
    pub(super) seed: u64,
    /// How long the screens have run.
    pub(super) ticks: u32,
    /// The music that is heard, unless none is.
    pub(super) music: Option<SoundName>,
}

impl SessionPast {
    /// Looks at a screen that has not opened yet, over a battle or not.
    pub(super) fn before(
        opening: &ScreenOpening,
        battle: Option<&BattlePlan>,
        music: Option<SoundName>,
    ) -> Self {
        Self {
            screen: opening.screen.clone(),
            arguments: opening.arguments.clone().into(),
            battle: battle.cloned().map(Box::new),
            held: opening.held,
            // The screen changes what it is given as soon as it opens.
            saved: opening.saved.apart(),
            names: opening.names.clone(),
            seed: opening.seed,
            ticks: opening.clock.ticks(),
            music,
        }
    }

    /// How the screen opens on this computer, apart from what the computer has of its own.
    pub(super) fn opening(&self) -> ScreenOpening {
        ScreenOpening {
            arguments: self
                .arguments
                .flatten_clone()
                .try_cast::<Map>()
                .unwrap_or_default(),
            held: self.held,
            saved: self.saved.clone(),
            clock: ScreenClock::from(self.ticks),
            names: self.names.clone(),
            ..ScreenOpening::new(self.screen.clone(), self.seed)
        }
    }

    /// Sums up what the scripts know, which has to be the same once it is on another computer.
    pub fn digest(&self) -> u64 {
        let mut digest = SessionDigest::default();
        digest.part(&self.arguments);
        digest.number(i64::from(self.saved.player.number()).cast_unsigned());
        for slot in self.saved.slots() {
            digest.map(&self.saved.slot(slot).parts());
        }
        digest.finish()
    }
}
