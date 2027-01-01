//! Join at a screen boundary, then feed historical inputs through the
//! normal lockstep clock. The viewer is not a third combatant.
use super::*;
use capsule_content::definition::battle::BattlePlan;
use capsule_network::{
    exchange::GameExchange,
    lockstep::{InputDelay, Lockstep, PlacePlay},
    message::{GamePast, HostUpdate, InputLog},
    room::{GameNumber, RoomPlace},
};
use capsule_session::RoomPast;
use std::time::{Duration, Instant};

pub struct History {
    exchange: GameExchange,
    clock: Lockstep,
}

impl History {
    /// The offline check currently supports one known stock plan. Require
    /// that plan before applying any state to the local battle.
    pub fn take_up(
        shelf: &SceneShelf,
        scene: Match,
        local: usize,
        expected: &BattlePlan,
        past: &GamePast,
    ) -> Result<(Duel, Self)> {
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
        let clock = Lockstep::taken_up(own, past, InputDelay::new(Duration::ZERO, 60));
        let mut exchange = GameExchange::default();
        exchange.take_up(past, 0);
        Ok((duel, Self { exchange, clock }))
    }

    pub fn receive(&mut self, place: RoomPlace, log: &InputLog) -> Result<()> {
        ensure!(place.index() < 2, "Unknown input history");
        if let Some(frames) = self.exchange.read_log(place, log)? {
            self.clock.receive(place, frames);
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

    pub fn next(&mut self) -> Result<Option<[WrittenTick; 2]>> {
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
    use capsule_network::{exchange::InputRun, message::PeerUpdate};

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
        let (mut duel, mut history) = History::take_up(&shelf, scene, 1, &plan, &past)?;
        assert_eq!(duel.ticks(), 731);
        assert_eq!(history.clock.tick(), 913);
        assert!(!history.advance(&mut duel)?);
        let mut live = Vec::new();
        for portion in logs.chunks_exact(4) {
            for (place, log) in &portion[..3] {
                history.receive(*place, log)?;
            }
            let (place, log) = &portion[3];
            live.push((*place, log.unpack()?.collect::<Vec<_>>()));
            if live.len() == 1 {
                assert!(!history.advance(&mut duel)?);
                assert_eq!(history.clock.tick(), past.tick);
            }
        }
        assert_eq!(history.clock.known(), 280);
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
                    others,
                    ..Default::default()
                };
                let mut stale = update.clone();
                stale.game = number.next();
                history.update(number, stale);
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
