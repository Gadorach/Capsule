use capsule_network::party::{PartyPass, PublicParty};
use rhai::Dynamic;
use serde::Serialize;

use super::{DeskTrouble, ReportedTrouble};
use crate::online::shared::note_value;

/// A party of the server that everybody may come into, as the player finds it.
#[derive(Debug, Clone)]
pub(super) struct FoundParty {
    /// What lets the player in.
    pub(super) pass: PartyPass,
    /// What the screens are told.
    pub(super) told: ReportedParty,
}

/// What the screens know of a party that everybody may come into.
#[derive(Debug, Clone, Serialize)]
pub(super) struct ReportedParty {
    /// What the screens name it by to go into it.
    pub(super) id: String,
    /// The name of its first player.
    pub(super) name: String,
    /// How many players there are.
    pub(super) players: usize,
    /// How many there can be.
    pub(super) most: usize,
    /// Whether a game goes on that those who come can play.
    pub(super) is_open: bool,
    /// What its first player shows, or nothing.
    pub(super) note: Dynamic,
    /// What prevents the player from coming, or nothing when their game is the same.
    pub(super) difference: Option<ReportedTrouble>,
}

impl FoundParty {
    /// A party that the server tells of.
    pub(super) fn new(party: PublicParty) -> Self {
        let PublicParty {
            pass,
            first,
            players,
            most,
            is_open,
            note,
            difference,
        } = party;
        let difference = difference.map(DeskTrouble::OtherGame);
        Self {
            pass,
            told: ReportedParty {
                id: pass.party_name(),
                name: first.into(),
                players,
                most,
                is_open,
                note: note_value(&note),
                difference: difference.map(|trouble| trouble.report()),
            },
        }
    }
}
