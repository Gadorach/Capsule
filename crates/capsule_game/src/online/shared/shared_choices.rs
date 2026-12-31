use capsule_content::modification::{ContentChoices, ModificationRole, ModificationSet};

use crate::online::fingerprint::{FingerprintError, changes_battles};

/// The mods and the additions that everybody plays with in the games of several computers.
///
/// Every mode is there, the additions are as the game has them, and the mods of the player that change more than what is seen or heard are set aside.
/// Each mod is told so that none has its usual state.
///
/// # Errors
/// Fails when a file of a mod cannot be read.
pub fn shared_choices(own: &ModificationSet) -> Result<ContentChoices, FingerprintError> {
    let mut choices = ContentChoices::default();
    let loaded = own.loaded.iter().map(|modification| (modification, true));
    let idle = own.idle.iter().map(|modification| (modification, false));
    for (modification, is_loaded) in loaded.chain(idle) {
        let is_on = match modification.role {
            ModificationRole::Multiplayer | ModificationRole::SharedMode => true,
            ModificationRole::Added => is_loaded && !changes_battles(modification)?,
        };
        let id = modification.manifest.id.clone();
        choices.modifications.insert(id, is_on);
    }
    Ok(choices)
}
