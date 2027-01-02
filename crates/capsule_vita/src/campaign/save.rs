//! Two alternating generations: even a torn write leaves the generation
//! we loaded intact. A bad pair is an error, never an implicit new game.
use super::*;
mod trade;
use std::{
    fs::File,
    io::{Read, Write},
    path::PathBuf,
};

const FORMAT: &[u8] = b"CAPSULE-STORY-1\n";
const MAX: u64 = 1024 * 1024;

#[derive(Clone)]
pub struct Store {
    root: Option<PathBuf>,
    generation: u64,
}
pub(crate) fn save_root() -> Option<PathBuf> {
    #[cfg(target_os = "vita")]
    return Some(PathBuf::from("ux0:data/capsule"));
    #[cfg(not(target_os = "vita"))]
    std::env::var_os("CAPSULE_PREVIEW_SAVE")
        .filter(|_| std::env::var_os("CAPSULE_CAPTURE").is_none())
        .map(PathBuf::from)
}
fn checksum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(2166136261, |hash, &byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16777619)
    })
}
impl Store {
    pub fn temporary() -> Self {
        Self {
            root: None,
            generation: 0,
        }
    }
    pub const PLAYERS: usize = 4;
    pub fn player(game: &Game, index: usize) -> Result<(Self, Option<Campaign>)> {
        let root = save_root();
        if let Some(root) = &root {
            trade::recover(game, root).context("Finishing the saved trade")?;
        }
        Self::load(game, Self::player_root(root, index)?)
    }
    fn player_root(root: Option<PathBuf>, index: usize) -> Result<Option<PathBuf>> {
        ensure!(index < Self::PLAYERS, "Invalid player number");
        // Keep the original pair of generations in place for player one.
        Ok(if index == 0 {
            root
        } else {
            root.map(|p| p.join(format!("player-{}", index + 1)))
        })
    }
    pub fn has_save(&self) -> bool {
        self.generation != 0
    }
    pub fn open(game: &Game) -> Result<(Self, Option<Campaign>)> {
        Self::player(game, 0)
    }
    fn load(game: &Game, root: Option<PathBuf>) -> Result<(Self, Option<Campaign>)> {
        let mut store = Self { root, generation: 0 };
        let mut found = None;
        let mut error = None;
        if store.root.is_some() {
            for slot in 0..2 {
                match store.read(game, slot) {
                    Ok(Some((generation, story))) if generation > store.generation => {
                        found = Some(story);
                        store.generation = generation;
                    }
                    Err(e) => {
                        checkpoint!("Story copy {slot}: {e:#}");
                        error = Some(e);
                    }
                    _ => {}
                }
            }
        }
        if found.is_none()
            && let Some(e) = error
        {
            return Err(e.context("No readable Story save; both copies preserved"));
        }
        Ok((store, found))
    }
    fn path(&self, slot: u64) -> PathBuf {
        self.root.as_ref().unwrap().join(format!("story-{slot}.cvsav"))
    }
    fn read(&self, game: &Game, slot: u64) -> Result<Option<(u64, Campaign)>> {
        let f = match File::open(self.path(slot)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            other => other?,
        };
        let mut bytes = Vec::new();
        f.take(MAX + 1).read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() as u64 <= MAX && bytes.starts_with(FORMAT) && bytes.len() > FORMAT.len() + 4,
            "Unknown or incomplete Story save"
        );
        let (sum, body) = bytes[FORMAT.len()..].split_at(4);
        ensure!(sum == checksum(body).to_le_bytes(), "Story checksum mismatch");
        let (generation, disc, story): (u64, String, Campaign) = rmp_serde::from_slice(body)?;
        ensure!(
            disc == game.library.assets.disc().image.game_id(),
            "Save is from another edition"
        );
        ensure!(
            generation > 0 && generation % 2 == slot,
            "Invalid save generation"
        );
        story.validate(game)?;
        Ok(Some((generation, story)))
    }
    pub fn write(&mut self, game: &Game, story: &Campaign) -> Result<()> {
        self.write_copy(game, story, false)
    }

    fn write_copy(&mut self, game: &Game, story: &Campaign, trading: bool) -> Result<()> {
        let mut restored;
        let story = if story.replaying() {
            restored = story.clone();
            restored.end_replay();
            &restored
        } else {
            story
        };
        story.validate(game)?;
        let generation = self
            .generation
            .checked_add(1)
            .context("Save generation overflow")?;
        let Some(root) = &self.root else {
            self.generation = generation;
            return Ok(());
        };
        let slot = generation % 2;
        let body = rmp_serde::to_vec_named(&(generation, game.library.assets.disc().image.game_id(), story))?;
        ensure!(
            body.len() + FORMAT.len() + 4 <= MAX as usize,
            "Story save too large"
        );
        std::fs::create_dir_all(root)?;
        let mut file = File::create(self.path(slot))?;
        file.write_all(FORMAT)?;
        file.write_all(&checksum(&body).to_le_bytes())?;
        file.write_all(&body)?;
        file.flush()?;
        if trading || cfg!(not(target_os = "vita")) {
            file.sync_all()?;
        }
        drop(file);
        let (actual, copy) = self.read(game, slot)?.context("Missing Story save")?;
        ensure!(
            actual == generation && copy == *story,
            "Story save verification failed"
        );
        self.generation = generation;
        Ok(())
    }
}
impl Campaign {
    fn validate(&self, game: &Game) -> Result<()> {
        ensure!(self.stock.valid(game), "Invalid Story inventory");
        self.check_pending(game)?;
        if let Some(id) = &self.pending_ending {
            ensure!(
                self.over
                    && self.begun
                    && game.missions.contains(id)
                    && game.library.missions[id]
                        .after_win
                        .iter()
                        .any(|step| step.act == "ending"),
                "Invalid pending ending"
            );
        }
        ensure!(
            self.level <= 7
                && self.clears <= 8
                && self.losses <= self.battles
                && self.time < 3
                && self.name.len() <= 64
                && self.ally <= 13
                && self.energy <= 9999
                && self.limit <= 9999,
            "Invalid Story status"
        );
        ensure!(
            self.places.contains(&self.place)
                && self.places.contains(&self.home)
                && self.places.contains(&self.previous)
                && self
                    .places
                    .iter()
                    .all(|&i| i < game.table("map_ways").map_or(0, |t| t.rows.len())),
            "Invalid Story map"
        );
        ensure!(
            game.library
                .missions
                .keys()
                .all(|id| self.missions.contains_key(id.as_str()))
                && game
                    .library
                    .events
                    .keys()
                    .all(|id| self.events.contains_key(id.as_str())),
            "Incomplete campaign"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn player_files_keep_the_old_save_and_recover_independently() -> Result<()> {
        let game = super::super::tests::game()?;
        let root = std::env::temp_dir().join(format!(
            "capsule-players-{}-{}",
            std::process::id(),
            crate::diagnostics::micros()
        ));
        let load = |id| Store::load(&game, Store::player_root(Some(root.clone()), id)?);
        for id in 0..Store::PLAYERS {
            let (mut store, old) = load(id)?;
            assert!(old.is_none());
            let mut story = Campaign::new(&game, id as u32 + 1)?;
            story.name = format!("Player {}", id + 1);
            story.stock.active = id;
            store.write(&game, &story)?;
            story.begun = true;
            store.write(&game, &story)?;
            if id == 2 {
                std::fs::write(store.path(0), b"interrupted")?;
            }
        }
        assert!(root.join("story-0.cvsav").is_file());
        let original = load(0)?.1.unwrap();
        let mut guest = original.clone();
        guest.stock.forces[0].name = "Guest".into();
        guest.stock.inspected(super::super::Pick::Borg(1));
        let mut temporary = Store::temporary();
        temporary.write(&game, &guest)?;
        assert!(temporary.root.is_none());
        assert_ne!(guest.stock, original.stock);
        assert_eq!(load(0)?.1.unwrap(), original);
        for id in 0..Store::PLAYERS {
            let story = load(id)?.1.unwrap();
            assert_eq!(story.name, format!("Player {}", id + 1));
            assert_eq!(story.stock.active, id);
            assert_eq!(story.begun, id != 2);
            assert_eq!(story.restart(&game, 0)?.name, story.name);
        }
        assert!(load(Store::PLAYERS).is_err());
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn a_full_inventory_recovers_the_draw_once_even_after_an_interrupted_decision() -> Result<()> {
        let game = super::super::tests::game()?;
        let root = std::env::temp_dir().join(format!(
            "capsule-full-{}-{}",
            std::process::id(),
            crate::diagnostics::micros()
        ));
        std::fs::create_dir(&root)?;
        let load = || Store::load(&game, Some(root.clone()));
        let mut story = Campaign::new(&game, 71)?;
        story.begun = true;
        story.fill_for_reward(&game, false)?;
        let (mut store, _) = load()?;
        store.write(&game, &story)?;
        let mut restored = load()?.1.unwrap();
        assert_eq!(restored.pending_reward(), story.pending_reward());
        assert!(restored.restart(&game, 0).is_err());
        let last = restored.stock.units.len() - 1;
        assert!(restored.stock.discard(&game, last));
        restored.resolve_reward(&game, true)?;
        assert!(restored.resolve_reward(&game, true).is_err());
        assert_eq!(restored.records.borgs, 1);
        assert_eq!(restored.stock.units[last].borg.as_str(), "pl0100");
        store.write(&game, &restored)?;
        assert!(load()?.1.unwrap().pending_reward().is_none());
        std::fs::write(store.path(0), FORMAT)?;
        let recovered = load()?.1.unwrap();
        assert_eq!(recovered.pending_reward(), story.pending_reward());
        assert_eq!(recovered.records.borgs, 0);
        assert_eq!(recovered.stock.units[last].borg.as_str(), "pl0000");
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn versus_keeps_a_stage_played_only_in_a_loss_before_restart() -> Result<()> {
        let game = super::super::tests::game()?;
        let mut story = Campaign::new(&game, 123)?;
        let initial = story.versus_stages(&game)?;
        let (id, stage) = game
            .missions
            .iter()
            .find_map(|id| {
                let mission = &game.library.missions[id];
                let stage = game.library.stages[&mission.battle.stage].number?;
                (!initial.contains(&stage)).then_some((id, stage))
            })
            .context("A stage locked at the beginning")?;
        story.missions.get_mut(id.as_str()).unwrap().losses = 1;
        // The old format has no past_stages. Its current loss still
        // unlocks the stage, including after the next restart and save.
        let old: Campaign = rmp_serde::from_slice(&rmp_serde::to_vec_named(&story)?)?;
        assert!(old.versus_stages(&game)?.contains(&stage));
        let restarted = old.restart(&game, 0)?;
        assert_eq!(restarted.missions[id.as_str()].losses, 0);
        let read: Campaign = rmp_serde::from_slice(&rmp_serde::to_vec_named(&restarted)?)?;
        assert!(read.versus_stages(&game)?.contains(&stage));
        assert!(read.restart(&game, 0)?.versus_stages(&game)?.contains(&stage));
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn replay_saves_inventory_without_overwriting_campaign_progress() -> Result<()> {
        let game = super::super::tests::game()?;
        let mut s = Campaign::new(&game, 13)?;
        s.begun = true;
        s.battles = 34;
        s.records.ticks = 6000;
        s.looks.insert(10, 1);
        s.stock.insert(1, 0);
        s.stock.forces[0].name = "Keep me".into();
        let m = &game.missions[0];
        s.cleared.entry(0).or_default().insert(m.clone());
        assert!(s.start_replay(&game, 0).is_err());
        s.level = 2;
        s.joined.insert(3);
        s.over = true;
        let mut live = s.restart(&game, 0)?;
        assert_eq!((live.level, live.clears(), live.battles), (0, 3, 0));
        assert_eq!(live.stock, s.stock);
        assert!(live.companions.contains(&3));
        assert!(live.restart(&game, 4).is_err());
        assert!(live.start_replay(&game, 3).is_err());
        assert!(live.start_replay(&game, 1).is_err());
        live.begun = true;
        live.records.ticks = 700;
        let mut expected = live.clone();
        live.start_replay(&game, 0)?;
        assert!(live.available(m) && !live.available(&game.missions[1]));
        assert!(
            live.builds_force
                && live.energy == 2200
                && live.immediate(&game).is_none()
                && live.waiting(&game).is_none()
        );
        live.home = 5;
        live.place = 5;
        live.ally = 3;
        live.stock.forces[0].name = "Replay".into();
        for won in [false, true] {
            let awards = live.finish(&game, m, won, &[1], &[])?;
            assert!(awards.gifts.is_empty() && live.available(m));
        }
        assert_eq!(live.stock.units[1].experience, 3);
        expected.stock = live.stock.clone();
        let root = std::env::temp_dir().join(format!(
            "capsule-replay-{}-{}",
            std::process::id(),
            crate::diagnostics::micros()
        ));
        std::fs::create_dir(&root)?;
        let (mut store, _) = Store::load(&game, Some(root.clone()))?;
        store.write(&game, &live)?;
        assert_eq!(Store::load(&game, Some(root.clone()))?.1, Some(expected.clone()));
        live.end_replay();
        assert_eq!(live, expected);
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn alternate_save_survives_interruption() -> Result<()> {
        let game = super::super::tests::game()?;
        let root = std::env::temp_dir().join(format!(
            "capsule-test-{}-{}",
            std::process::id(),
            crate::diagnostics::micros()
        ));
        std::fs::create_dir(&root)?;
        let load = || Store::load(&game, Some(root.clone()));
        let (mut store, empty) = load()?;
        assert!(empty.is_none());
        let mut first = Campaign::new(&game, 17)?;
        // The previous format omitted both of the collection sets.
        first.stock.owned.clear();
        first.records.ticks = 123456;
        first.records.commanders[12].beside = 8;
        store.write(&game, &first)?;
        assert_eq!(load()?.1, Some(first.clone()));
        let mut next = first.clone();
        next.begun = true;
        next.stock.seen.insert(("pl0004".parse()?, "silver".into()));
        next.stock.insert(1, 0);
        store.write(&game, &next)?;
        assert_eq!(load()?.1, Some(next.clone()));
        std::fs::write(store.path(0), FORMAT)?;
        let (mut store, restored) = load()?;
        assert_eq!(restored, Some(first));
        store.write(&game, &next)?;
        assert!(next.stock.copy_force());
        assert!(next.stock.insert(2, 0));
        assert!(next.stock.discard(&game, 1));
        assert_eq!(next.stock.slots(), [1, 0]);
        assert_eq!(next.stock.forces[0].slots, [0]);
        next.over = true;
        next.pending_ending = Some("mission_022".parse()?);
        store.write(&game, &next)?;
        assert_eq!(load()?.1, Some(next.clone()));
        next.stock.forces[0].slots.push(0);
        assert!(store.write(&game, &next).is_err());
        for i in 0..2 {
            std::fs::write(store.path(i), b"bad")?;
        }
        assert!(load().is_err());
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
}
