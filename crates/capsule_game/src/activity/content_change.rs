use capsule_content::modification::ContentChoices;

use super::FirstActivity;

/// Other mods and additions a screen has asked for.
#[derive(Debug, Clone)]
pub struct ContentChange {
    /// What the player has turned on or off.
    pub choices: ContentChoices,
    /// What comes once the content is loaded again.
    pub first: FirstActivity,
}
