use std::time::Duration;

use tracing::info;

use super::PlayerHub;
use crate::hub::Errand;
use crate::hub::awaited::Awaited;
use crate::hub::duel::Duel;
use crate::hub::stay::Stay;
use crate::message::GuestMessage;
use crate::service::{Contest, ContestNumber, PlayerRequest};

/// Time after which what a duel still needs is asked again, the other player not being ready yet.
const ASKING_TIME: Duration = Duration::from_secs(1);

impl PlayerHub {
    /// Leaves the others to play against somebody, whom the player does not have to know.
    pub(super) fn meet_opponent(&mut self, contest: Contest, now: Duration) {
        self.leave_party();
        self.show_party(false);
        self.errand = None;
        self.requests.push(PlayerRequest::Come(contest.number));
        self.duel = Some(Duel {
            until: now + Duration::from_secs(contest.patience.into()),
            contest,
            asks_at: now,
            has_started: false,
            is_over: false,
        });
        self.follow_duel(now);
    }

    /// The server has told how a battle ends, whose players part once they do not play any more.
    pub fn end_duel(&mut self, number: ContestNumber) {
        if let Some(duel) = &mut self.duel
            && duel.contest.number == number
        {
            duel.is_over = true;
        }
    }

    /// Tells the server that the battle starts.
    pub(super) fn start_duel(&mut self) {
        if let Some(duel) = &mut self.duel
            && !duel.has_started
        {
            duel.has_started = true;
            self.requests.push(PlayerRequest::Start(duel.contest.number));
        }
    }

    const fn ask_later(&mut self, now: Duration) {
        if let Some(duel) = &mut self.duel {
            duel.asks_at = now.saturating_add(ASKING_TIME);
        }
    }

    /// Goes on until both players of a duel are together, then lets them play.
    pub(super) fn follow_duel(&mut self, now: Duration) {
        let is_playing = self.is_playing();
        let Some(duel) = &mut self.duel else {
            return;
        };
        if duel.is_over || (!duel.has_started && now > duel.until) {
            if !is_playing {
                self.duel = None;
                self.errand = None;
                self.leave_party();
            }
            return;
        }
        if duel.has_started || is_playing {
            return;
        }
        let (opponent, until) = (duel.opponent(), duel.until);
        let is_time = now >= duel.asks_at;
        if duel.contest.is_host {
            let awaited = Awaited {
                name: duel.contest.opponent.name.clone(),
                // The server has already compared what the battles it gives are played with.
                has_same_game: true,
                until,
            };
            if self.party().is_ready() {
                if is_time {
                    info!("the duel starts");
                    self.ask_later(now);
                    self.tell_keeper(GuestMessage::Start, now);
                }
            } else if let Stay::Own(party) = &mut self.stay {
                party.expect(opponent, awaited);
            }
            return;
        }
        if !is_time || self.is_together(&opponent) {
            return;
        }
        self.ask_later(now);
        self.errand = Some(Errand {
            friend: opponent,
            host: None,
            word: None,
            until,
        });
        self.knock_at(opponent);
    }
}
