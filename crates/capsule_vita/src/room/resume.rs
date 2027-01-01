//! Join at a screen boundary, then feed historical inputs through the
//! normal lockstep clock. The viewer is not a third combatant.
use super::*;
use capsule_content::definition::battle::BattlePlan;
use capsule_network::{
    exchange::GameExchange,
    lockstep::{InputDelay, Lockstep, PlacePlay},
    message::{self, HostMessage, HostUpdate, PeerMessage, PeerUpdate},
    room::{GameNumber, RoomPlace},
};
use capsule_session::RoomPast;
use std::time::{Duration, Instant};

pub struct History {
    exchange: GameExchange,
    clock: Lockstep,
    told: bool,
}

impl History {
    /// The offline check currently supports one known stock plan. Require
    /// that plan before applying any state to the local battle.
    pub fn take_up(
        shelf: &SceneShelf,
        scene: Match,
        local: usize,
        expected: &BattlePlan,
        frame: &[u8],
    ) -> Result<(Duel, Self)> {
        let PeerMessage::Host(HostMessage::Past {
            past,
            entrances,
            trip,
        }) = PeerMessage::from_frame(frame)?
        else {
            anyhow::bail!("Expected a room checkpoint");
        };
        let own = RoomPlace::try_from(2)?;
        ensure!(
            past.seats > 2 && past.places.keys().copied().eq(RoomPlace::all().take(2)),
            "Expected a two-player game with room to join"
        );
        let RoomPast::<String> {
            content,
            session,
            sounds,
        } = RoomPast::unpack(&past.data)?;
        ensure!(
            session.screen.as_str() == SCREEN
                && session.seed == SEED
                && session.battle.as_deref() == Some(expected),
            "Different room battle"
        );
        ensure!(
            content.prizes.is_empty() && content.gifts.is_empty(),
            "Room additions are unsupported"
        );
        let duel = Duel::from_opening(shelf, scene, local, session.opening(), content.voices, sounds)?;
        let clock = Lockstep::taken_up(own, &past, InputDelay::new(trip, 60));
        let mut exchange = GameExchange::default();
        exchange.take_up(&past, entrances);
        Ok((
            duel,
            Self {
                exchange,
                clock,
                told: false,
            },
        ))
    }

    /// Accept only the ordered history for the two seats in this duel.
    /// Repeated ranges are harmless, but the end marker is final.
    pub fn receive(&mut self, frame: &[u8]) -> Result<()> {
        ensure!(!self.told, "Room history already complete");
        match PeerMessage::from_frame(frame)? {
            PeerMessage::Host(HostMessage::Log { place, log }) => {
                ensure!(place.index() < 2, "Unknown input history");
                if let Some(frames) = self.exchange.read_log(place, &log)? {
                    self.clock.receive(place, frames);
                }
            }
            PeerMessage::Host(HostMessage::PastTold) => self.told = true,
            _ => anyhow::bail!("Unexpected message in room history"),
        }
        Ok(())
    }

    // Keep the same input counters across the transition from logs to
    // datagrams. Resends may cover the end of the history.
    pub fn update(&mut self, game: GameNumber, update: HostUpdate) {
        for (place, frames) in self.exchange.receive(game, update) {
            self.clock.receive(place, frames);
        }
    }

    pub fn enter(&mut self, place: RoomPlace, tick: u32) {
        self.exchange.enter(place);
        self.clock.enter(place, tick);
    }

    /// A late viewer contributes neutral input for its own place. The two
    /// active fighters keep their original ports.
    pub fn packet(&mut self, game: GameNumber, now: Duration) -> Result<Option<Vec<u8>>> {
        while self.clock.wants_own() {
            let input = WrittenTick::new(UnitCommand::default(), 0);
            let frame = capsule_network::exchange::InputFrame::try_from(postcard::to_allocvec(&input)?)?;
            self.clock.give_own(frame.clone());
            self.exchange.play(frame)?;
        }
        Ok(self
            .exchange
            .update(game, now)
            .map(|update| message::written(&PeerUpdate::Guest(update)))
            .transpose()?)
    }

    pub fn next(&mut self) -> Result<Option<[WrittenTick; 2]>> {
        if !self.told {
            return Ok(None);
        }
        let Some(played) = self.clock.advance(Instant::now()) else {
            return Ok(None);
        };
        let mut inputs = std::array::from_fn(|_| WrittenTick::new(UnitCommand::default(), 0));
        for (place, input) in RoomPlace::all().zip(&mut inputs) {
            match played.get(&place) {
                Some(PlacePlay::Quiet) => (),
                Some(PlacePlay::Frame(frame)) => {
                    *input = postcard::from_bytes(frame.as_bytes())
                        .unwrap_or_else(|_| WrittenTick::new(UnitCommand::default(), 0));
                }
                _ => anyhow::bail!("Missing room participant"),
            }
        }
        Ok(Some(inputs))
    }

    pub fn advance(&mut self, duel: &mut Duel) -> Result<bool> {
        let Some(inputs) = self.next()? else {
            return Ok(false);
        };
        ensure!(duel.advance(inputs)?.is_none(), "Catch-up left the battle");
        // Speech still runs on the game clock, including pauses, but no
        // old sound or music order should escape into the output worker.
        duel.hears = false;
        #[cfg(any(vita_debugger, feature = "preview"))]
        duel.voices.playback.clear();
        Ok(true)
    }
}

#[cfg(all(test, not(target_os = "vita")))]
mod tests {
    use super::*;
    use capsule_network::{
        exchange::InputRun,
        message::{GamePast, GuestMessage, InputLog},
    };

    type Archive = (GamePast, Vec<(RoomPlace, InputLog)>, Vec<(u64, u64)>);

    #[test]
    #[ignore = "requires CAPSULE_DISC, CAPSULE_CACHE and CAPSULE_ROOM_PAST from desktop"]
    fn take_up_desktop_battle_and_continue_after_pause() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let path = std::env::var_os("CAPSULE_ROOM_PAST").context("room past")?;
        let (past, logs, checks): Archive = postcard::from_bytes(&std::fs::read(path)?)?;
        ensure!(
            checks.len() == 600 && logs.len() == 8,
            "Expected full desktop duel"
        );
        let mut game = Game::load(
            crate::paths(disc.into(), "../../content"),
            std::path::Path::new(&cache),
        )?;
        let shelf = shelf(&mut game, |_| Ok(()))?;
        let (plan, seed) = plan(&game)?;
        let scene = game.deploy(plan.clone(), seed, true)?;
        let frame = PeerMessage::Host(HostMessage::Past {
            past: Box::new(past.clone()),
            entrances: 2,
            trip: Duration::from_millis(40),
        })
        .framed()?;
        let (mut duel, mut history) = History::take_up(&shelf, scene, 1, &plan, &frame)?;
        assert_eq!(duel.ticks(), 731);
        assert_eq!(history.clock.tick(), 913);
        assert!(!history.advance(&mut duel)?);
        let mut live = Vec::new();
        for portion in logs.chunks_exact(4) {
            for (place, log) in &portion[..3] {
                history.receive(
                    &PeerMessage::Host(HostMessage::Log {
                        place: *place,
                        log: log.clone(),
                    })
                    .framed()?,
                )?;
            }
            let (place, log) = &portion[3];
            live.push((*place, log.unpack()?.collect::<Vec<_>>()));
            if live.len() == 1 {
                assert!(!history.advance(&mut duel)?);
                assert_eq!(history.clock.tick(), past.tick);
            }
        }
        assert_eq!(history.clock.known(), 280);
        assert!(!history.advance(&mut duel)?);
        assert!(
            history
                .receive(&PeerMessage::Guest(GuestMessage::Start).framed()?)
                .is_err()
        );
        assert!(
            history
                .receive(
                    &PeerMessage::Host(HostMessage::Log {
                        place: RoomPlace::try_from(2)?,
                        log: logs[0].1.clone(),
                    })
                    .framed()?
                )
                .is_err()
        );
        let end = PeerMessage::Host(HostMessage::PastTold).framed()?;
        assert!(history.receive(&end[..end.len() - 1]).is_err());
        history.receive(&end)?;
        assert!(history.receive(&end).is_err());
        let number = GameNumber::default().next();
        for (index, expected) in checks.iter().enumerate() {
            if index < 280 {
                assert!(history.advance(&mut duel)?);
                assert!(!duel.hears);
                #[cfg(feature = "preview")]
                assert_eq!(duel.playback().count(), 0);
            } else {
                if index == 280 {
                    assert_eq!(duel.pause(), Some((38, 1, 1)));
                    assert!(!history.advance(&mut duel)?);
                }
                // The first live datagram overlaps the last logged frame.
                let others = live
                    .iter()
                    .map(|(place, frames)| {
                        let i = index - 265;
                        let run = InputRun::taken(
                            frames[i - 1].0,
                            [frames[i - 1].1.clone(), frames[i].1.clone()],
                            PeerUpdate::ROOM / 2,
                        );
                        (*place, run)
                    })
                    .collect();
                let update = HostUpdate {
                    game: number,
                    entrances: 2,
                    others,
                    ..Default::default()
                };
                let mut stale = update.clone();
                stale.game = number.next();
                history.update(number, stale);
                let mut old_roster = update.clone();
                old_roster.entrances = 1;
                history.update(number, old_roster);
                assert_eq!(history.clock.known(), 0);
                history.update(number, update.clone());
                history.update(number, update);
                assert_eq!(history.clock.known(), 1);
                let input = history.next()?.context("Missing live tick")?;
                assert!(duel.advance(input)?.is_none());
                if index == 299 {
                    assert!(duel.pause().is_none() && duel.hears);
                }
            }
            assert_eq!(history.clock.tick(), past.tick + index as u32 + 1);
            assert_eq!(duel.ticks(), 732 + index as u32);
            assert_eq!(
                (duel.scene.battle.digest(), duel.digest()),
                *expected,
                "desktop tick {}",
                index + 1
            );
        }
        assert_eq!(duel.pauses, 45);
        eprintln!(
            "Rejoined desktop: 280 historical and 320 live ticks matched, {:016x}",
            duel.digest()
        );
        Ok(())
    }
}
