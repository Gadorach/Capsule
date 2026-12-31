use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::placing_error::unreadable;
use super::{GameFolder, PlacingError};
use crate::release::{Release, digest_of};

/// Folders of a release whose files the player can change from the game, and keeps once they have.
const PLAYER_FOLDERS: [&str; 2] = [
    "content/definitions/retouches/",
    "content/definitions/soundtracks/",
];

/// What changes in a copy of the game for it to become another release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdatePlan {
    /// The program that is running.
    pub program: String,
    /// The files that come from the other release.
    pub placed: BTreeSet<String>,
    /// The files that go away.
    pub removed: BTreeSet<String>,
}

impl UpdatePlan {
    /// What changes between the release that a copy is and another one.
    ///
    /// Only what one of them lists can change.
    ///
    /// # Errors
    /// Fails when a file of the copy cannot be read.
    pub fn between(game: &GameFolder, own: &Release, next: &Release) -> Result<Self, PlacingError> {
        let mut plan = Self {
            program: own.program.clone(),
            placed: BTreeSet::new(),
            removed: BTreeSet::new(),
        };
        let names: BTreeSet<_> = own.files.keys().chain(next.files.keys()).collect();
        for name in names {
            let path = game.file(name);
            let present = digest_of(&path).map_err(unreadable(path))?;
            let own = own.files.get(name).map(|file| file.digest);
            let next = next.files.get(name).map(|file| file.digest);
            let is_players = PLAYER_FOLDERS.iter().any(|folder| name.starts_with(folder));
            if present == next || is_players && present != own {
                continue;
            }
            let changed = if next.is_some() {
                &mut plan.placed
            } else {
                &mut plan.removed
            };
            changed.insert(name.clone());
        }
        Ok(plan)
    }

    /// Every file that changes, the program being the last one.
    pub(super) fn names(&self) -> Vec<&str> {
        let names = self.removed.iter().chain(&self.placed).map(String::as_str);
        let mut names: Vec<_> = names.collect();
        names.sort_by_key(|name| *name == self.program);
        names
    }
}
