use capsule_content::definition::battle::BattlePlan;
use capsule_content::definition::common::DefinitionId;
use capsule_content::modification::ContentChoices;
use rhai::Map;

/// What a screen asks the game.
#[derive(Debug, Clone)]
pub enum ScreenRequest {
    /// Show another screen.
    Open {
        /// The other screen.
        screen: DefinitionId,
        /// What it is given.
        arguments: Map,
    },
    /// Show another screen for a while, the one that asks waiting until the other closes.
    Visit {
        /// The other screen.
        screen: DefinitionId,
        /// What it is given.
        arguments: Map,
    },
    /// Go back to the screen that waits for this one.
    Close,
    /// Start a battle, with another screen over it.
    Fight {
        /// The battle.
        plan: Box<BattlePlan>,
        /// The screen over it, which goes on to another one once the battle is over.
        screen: DefinitionId,
        /// What that screen is given.
        arguments: Map,
    },
    /// Load the content again, this screen being over once another one is there.
    Reload {
        /// What the player has turned on or off.
        choices: ContentChoices,
        /// The other screen.
        screen: DefinitionId,
        /// What it is given.
        arguments: Map,
    },
    /// Leave the game.
    Quit,
}
