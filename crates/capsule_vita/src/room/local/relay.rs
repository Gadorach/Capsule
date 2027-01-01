//! The offline duel drives the desktop host with synthetic identities and
//! empty save offers. Only the delivery of messages is simulated.
use super::*;
use capsule_content::library::VoiceLengths;
use capsule_network::{
    message::{GamePast, SharedData},
    room::{RoomOffer, RoomPlayer},
};
use std::collections::BTreeMap;

// The diagnostic never offers any player save fields.
type Offer = RoomOffer<VoiceLengths, BTreeMap<String, ()>>;

pub(super) const fn key(index: u8) -> PublicKey {
    PublicKey::new([index; PublicKey::BYTES])
}

fn guest(message: GuestMessage) -> Result<GuestMessage> {
    let frame = PeerMessage::Guest(message).framed()?;
    let PeerMessage::Guest(decoded) = PeerMessage::from_frame(&frame)? else {
        anyhow::bail!("Expected a guest message")
    };
    Ok(decoded)
}

fn receive(message: HostMessage) -> Result<HostMessage> {
    let frame = PeerMessage::Host(message).framed()?;
    let PeerMessage::Host(decoded) = PeerMessage::from_frame(&frame)? else {
        anyhow::bail!("Expected a host message")
    };
    Ok(decoded)
}

fn offer(game: GameNumber, place: RoomPlace, edition: &str) -> Result<SharedData> {
    let data = Offer {
        seed: SEED + place.index() as u64,
        edition: edition.to_owned(),
        voices: Default::default(),
        saved: Default::default(),
        gifts: vec![],
        prizes: vec![],
        note: Default::default(),
    }
    .pack()?;
    let GuestMessage::Bring { game: named, data } = guest(GuestMessage::Bring { game, data })? else {
        anyhow::bail!("Expected an offer")
    };
    ensure!(named == game, "Stale offer");
    Ok(data)
}

pub(super) fn gather(
    keys: [PublicKey; 2],
    places: [RoomPlace; 2],
    edition: &str,
) -> Result<(HostRoom, InputDelay)> {
    let game = GameNumber::default().next();
    let players = [
        RoomPlayer {
            place: places[0],
            name: "Host".parse()?,
        },
        RoomPlayer {
            place: places[1],
            name: "Guest".parse()?,
        },
    ];
    let mut letters = Vec::new();
    let mut host = HostRoom::open(
        game,
        keys.into_iter().zip(players.clone()),
        Duration::ZERO,
        &mut letters,
    );
    let mut offers = [BTreeMap::new(), BTreeMap::new()];
    let mut started = [false; 2];
    for (id, message) in std::mem::take(&mut letters) {
        let HostMessage::Gathering {
            game: named,
            place,
            players: seats,
        } = receive(message)?
        else {
            anyhow::bail!("Expected room assignments")
        };
        let i = place.index();
        ensure!(
            named == game && keys.get(i) == Some(&id) && seats == players,
            "Wrong room assignment"
        );
        let data = offer(game, place, edition)?;
        offers[i].insert(place, Offer::unpack(&data)?);
        host.bring(place, data, &mut letters)?;
        host.follow_start(Duration::ZERO, &mut letters);
    }
    for (id, message) in letters {
        let i = keys.iter().position(|&k| k == id).context("Unknown recipient")?;
        match receive(message)? {
            HostMessage::Brought { place, data } => {
                ensure!(
                    place == places[1 - i] && offers[i].insert(place, Offer::unpack(&data)?).is_none(),
                    "Unexpected offer"
                );
            }
            HostMessage::Starting { trip } => {
                ensure!(
                    !started[i] && offers[i].len() == 2 && trip.is_zero(),
                    "Unexpected start"
                );
                let agreed = Offer::agree(offers[i].iter().map(|(&p, o)| (p, o)), VoiceLengths::longest)?;
                ensure!(
                    agreed.seed == SEED && agreed.edition == edition,
                    "Room settings differ"
                );
                started[i] = true;
            }
            _ => anyhow::bail!("Unexpected room setup message"),
        }
    }
    ensure!(started == [true, true], "Incomplete room setup");
    Ok((host, InputDelay::new(Duration::ZERO, 60)))
}

pub(super) fn keep(host: &mut HostRoom, past: GamePast) -> Result<()> {
    let GuestMessage::Keep { game, past } = guest(GuestMessage::Keep {
        game: host.number(),
        past: Box::new(past),
    })?
    else {
        anyhow::bail!("Expected checkpoint")
    };
    ensure!(game == host.number(), "Stale checkpoint");
    host.keep(RoomPlace::HOST, *past);
    ensure!(host.is_open(), "Host rejected checkpoint");
    Ok(())
}

pub(super) fn join(host: &mut HostRoom, edition: &str) -> Result<(PublicKey, RoomPlace, Vec<Vec<u8>>)> {
    let id = key(2);
    let mut letters = Vec::new();
    host.ask(id, &"Viewer".parse()?, true);
    let place = RoomPlace::try_from(2)?;
    ensure!(
        host.seat_awaiting(&mut letters) == [(id, place)],
        "No spectator seat"
    );
    let (to, message) = letters.pop().context("No viewer assignment")?;
    let HostMessage::Gathering {
        game,
        place: assigned,
        ..
    } = receive(message)?
    else {
        anyhow::bail!("Expected viewer assignment")
    };
    ensure!(
        to == id && assigned == place && game == host.number(),
        "Incorrect viewer assignment"
    );
    host.bring(place, offer(game, place, edition)?, &mut letters)?;
    // As on desktop the existing players get the new member's offer.
    for (_, message) in letters.drain(..) {
        let HostMessage::Brought { place: from, data } = receive(message)? else {
            anyhow::bail!("Expected the viewer's offer")
        };
        ensure!(
            from == place && Offer::unpack(&data)?.saved.is_empty(),
            "Unexpected viewer save"
        );
    }
    let mut frames = Vec::new();
    // A 280-tick duel fits in one log per seat. Step the simulated relay
    // clock through delivery, without sleeping or advancing either player.
    for step in 0..4 {
        host.follow_arrivals(
            Duration::from_secs(5) + Duration::from_millis(step * 20),
            Duration::ZERO,
            &mut letters,
        );
        for (to, message) in letters.drain(..) {
            ensure!(to == id, "History sent to another player");
            let end = matches!(message, HostMessage::PastTold);
            frames.push(PeerMessage::Host(message).framed()?);
            if end {
                return Ok((id, place, frames));
            }
        }
    }
    anyhow::bail!("Incomplete room history")
}

pub(super) fn arrive(host: &mut HostRoom, keys: [PublicKey; 2], viewer: &Viewer) -> Result<u32> {
    let request = guest(GuestMessage::Arrive(host.number()))?;
    ensure!(
        request == GuestMessage::Arrive(host.number()),
        "Unexpected arrival"
    );
    let mut letters = Vec::new();
    host.arrive(viewer.place, &mut letters)?;
    let mut ticks = BTreeMap::new();
    for (id, message) in letters {
        let HostMessage::Entered { place, tick, .. } = receive(message)? else {
            anyhow::bail!("Expected an entrance")
        };
        ensure!(
            place == viewer.place && tick > JOIN_TICK && ticks.insert(id, tick).is_none(),
            "Unexpected entrance"
        );
    }
    let tick = *ticks.get(&viewer.key).context("Viewer did not enter")?;
    ensure!(
        keys.iter().all(|id| ticks.get(id) == Some(&tick)),
        "Entrance ticks differ"
    );
    Ok(tick)
}

#[cfg(all(test, not(target_os = "vita")))]
impl Pair {
    // Only the host tests run two independent battles. Route their real
    // digests through the same guest and host messages used on desktop.
    pub fn compare(
        &self,
        from: usize,
        state: capsule_network::message::StateDigest,
        watches: &mut [capsule_network::lockstep::DigestWatch; 2],
    ) -> Result<()> {
        let GuestMessage::Compare { game, state } = guest(GuestMessage::Compare {
            game: self.host.number(),
            state,
        })?
        else {
            anyhow::bail!("Expected a comparison")
        };
        ensure!(game == self.host.number(), "Stale comparison");
        let mut letters = Vec::new();
        self.host.compare(self.places[from], state, &mut letters)?;
        ensure!(letters.len() == 1, "Expected one other player");
        let (id, message) = letters.pop().unwrap();
        let HostMessage::Compared { place, state } = receive(message)? else {
            anyhow::bail!("Expected a forwarded comparison")
        };
        ensure!(
            place == self.places[from] && id == self.keys[1 - from],
            "Wrong comparison seats"
        );
        watches[1 - from].hear(place, state)?;
        Ok(())
    }
}
