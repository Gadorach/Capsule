use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use capsule_content::definition::PictureDefinition;
use capsule_content::definition::common::{DefinitionId, InvalidDefinitionId};
use capsule_content::library::ContentLibrary;
use capsule_screen::saved::SavedSlots;
use capsule_simulation::battle::UnitThreads;
use clap::Args;

use super::BattleOptions;
use crate::activity::{FirstActivity, SessionSetup};
use crate::settings::SavedBattle;

/// The first screen, unless the player asks for another one.
const FIRST_SCREEN: &str = "opening";

/// What the game starts with.
#[derive(Debug, Clone, Args)]
pub struct StartOptions {
    /// First screen.
    #[arg(long, global = true, env = "CAPSULE_SCREEN")]
    pub screen: Option<DefinitionId>,
    /// Start with the battle described by the other options.
    #[arg(long, global = true, env = "CAPSULE_FIGHT")]
    pub fight: bool,
    /// What the luck of the screens comes from, or nothing for the clock.
    #[arg(long, global = true, env = "CAPSULE_SEED")]
    pub seed: Option<u64>,
    /// The battle.
    #[command(flatten)]
    pub battle: BattleOptions,
}

impl StartOptions {
    /// Whether the player asks for something else than the beginning of the game.
    pub fn is_given(&self) -> bool {
        self.screen.is_some() || self.has_battle()
    }

    fn has_battle(&self) -> bool {
        self.fight || self.battle.is_given()
    }

    /// The first screen.
    ///
    /// # Errors
    /// Fails when its name is not valid.
    pub fn first_screen(&self) -> Result<DefinitionId, InvalidDefinitionId> {
        self.screen.clone().map_or_else(|| FIRST_SCREEN.parse(), Ok)
    }

    /// What the options describe, completed with the last battle.
    ///
    /// # Errors
    /// Fails when the content lacks something a battle needs.
    pub fn session(&self, library: ContentLibrary, saved: &SavedBattle) -> anyhow::Result<SessionSetup> {
        Ok(SessionSetup {
            battle: self.battle.setup(&library, saved)?,
            first: if self.has_battle() {
                FirstActivity::Battle { is_bare: false }
            } else {
                FirstActivity::screen(self.first_screen()?)
            },
            saved: SavedSlots::default(),
            save_files: None,
            seed: self.seed.unwrap_or_else(clock_seed),
            // The game has only one battle at once.
            threads: UnitThreads::Several,
            window: PictureDefinition::ORIGINAL_SHAPE,
            shared: None,
            library: Arc::new(library),
        })
    }
}

/// A number that changes from one start to the next.
fn clock_seed() -> u64 {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH);
    elapsed.map_or(0, |elapsed| elapsed.as_secs() ^ u64::from(elapsed.subsec_nanos()))
}
