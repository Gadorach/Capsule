use std::sync::Arc;

use capsule_content::modification::CarriedModification;
use capsule_network::service::Prize;
use tracing::info;

use super::OnlineDesk;
use crate::online::desk::{DeskLine, DeskTrouble, PrizeStep};
use crate::online::room::RoomStart;

impl OnlineDesk {
    /// The mods in memory that the content has to be read with, in the order they are loaded.
    pub fn prizes(&self) -> &[Arc<CarriedModification>] {
        self.chest.carried()
    }

    /// Learns what the player has won, whose files come one after the other with those that everybody has.
    pub(super) fn win(&mut self, prizes: Vec<Prize>) {
        let DeskLine::Open(line) = &self.line else {
            return;
        };
        for request in self.chest.win(prizes, line.account.key.public()) {
            line.link.fetch(request);
        }
    }

    /// Gives the game of the party once what the server gives for it is there.
    pub(super) fn start(&mut self) -> Option<RoomStart> {
        let DeskLine::Open(line) = &mut self.line else {
            return None;
        };
        let mut start = line.start.take()?;
        match self.chest.of_everybody(&start.content) {
            PrizeStep::Waits(requests) => {
                requests.into_iter().for_each(|request| line.link.fetch(request));
                line.start = Some(start);
                None
            }
            PrizeStep::Lost => {
                self.refuse(&DeskTrouble::ServerAway);
                None
            }
            PrizeStep::Ready(carried) => {
                start.carried = carried;
                info!(trip = ?start.trip, players = start.names.len(), mods = start.carried.len(), "everybody plays");
                line.is_playing = true;
                if let Some(summons) = self.served.summons.as_mut().filter(|_| start.contest().is_some()) {
                    summons.port = Some(start.game.place().index());
                }
                self.told = None;
                Some(*start)
            }
        }
    }
}
