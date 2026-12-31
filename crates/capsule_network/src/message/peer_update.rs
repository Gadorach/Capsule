use serde::{Deserialize, Serialize};

use super::{GuestUpdate, HostUpdate, WireMessage};
use crate::exchange::InputRun;
use crate::room::RoomPlace;

/// What two computers repeat to each other during a game, any of which may be lost.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PeerUpdate {
    /// Told to the computer that keeps the party.
    Guest(GuestUpdate),
    /// Told by this computer.
    Host(HostUpdate),
}

impl PeerUpdate {
    /// Bytes for what a player plays, in what the player repeats.
    pub const OWN_ROOM: usize = 400;
    /// Bytes for what all the others play, in what a player is told.
    pub const ROOM: usize = 1000;
    /// Bytes of it under which what was sent before goes again.
    ///
    /// In the largest party, there is room for each tick to go twice, so that a lost packet does not stop everybody.
    pub const LIGHT: usize = 420;

    /// The part of some bytes that the ticks of each of the others can take.
    #[must_use]
    pub const fn share(room: usize, others: usize) -> usize {
        let others = if others == 0 { 1 } else { others };
        // The place comes with the run.
        (room / others).saturating_sub(InputRun::WRAPPING + size_of::<RoomPlace>())
    }
}

/// It goes in a single packet, whatever the network between the computers is.
impl WireMessage for PeerUpdate {
    const LONGEST: usize = 1100;
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::exchange::InputFrame;
    use crate::message::written;
    use crate::room::GameNumber;

    fn longest(room: usize) -> InputRun {
        let frame = InputFrame::try_from(vec![u8::MAX; InputFrame::LONGEST]).expect("a tick");
        InputRun::taken(u32::MAX, std::iter::repeat_n(frame, InputRun::LONGEST), room)
    }

    #[test]
    fn the_longest_updates_go_in_a_packet() {
        for others in 1..RoomPlace::COUNT {
            let run = longest(PeerUpdate::share(PeerUpdate::ROOM, others));
            assert!(!run.is_empty(), "{others} others");
            let others = RoomPlace::all().skip(1).take(others);
            let update = PeerUpdate::Host(HostUpdate {
                game: GameNumber::default(),
                entrances: u32::MAX,
                heard: u32::MAX,
                others: others
                    .map(|place| (place, run.clone()))
                    .collect::<BTreeMap<_, _>>(),
            });
            written(&update).expect("an update that is not too long");
        }
        let update = PeerUpdate::Guest(GuestUpdate {
            game: GameNumber::default(),
            entrances: u32::MAX,
            own: longest(PeerUpdate::OWN_ROOM),
            heard: [u32::MAX; RoomPlace::COUNT],
        });
        written(&update).expect("an update that is not too long");
    }
}
