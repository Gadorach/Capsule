//! A trade commits two players together. Publish both destinations before
//! writing either alternating save. Replaying a published trade is idempotent.
use super::*;
use std::{fs, path::Path};

const PENDING: &str = "trade.pending";
const HEADER: &[u8] = b"CAPSULE-TRADE-1\n";
const LIMIT: u64 = MAX * 2 + 1024;

#[derive(Serialize, Deserialize)]
struct Trade {
    disc: String,
    slots: [usize; 2],
    generations: [u64; 2],
    before: [u32; 2],
    after: [Campaign; 2],
}

fn load(game: &Game, root: &Path, slot: usize) -> Result<(Store, Campaign)> {
    let dir = Store::player_root(Some(root.to_owned()), slot)?;
    let (store, saved) = Store::load(game, dir)?;
    Ok((store, saved.context("Trade needs two saved players")?))
}

fn fingerprint(campaign: &Campaign) -> Result<u32> {
    Ok(checksum(&rmp_serde::to_vec_named(campaign)?))
}

impl Store {
    pub(crate) fn save_trade(
        game: &Game,
        slots: [usize; 2],
        before: [&Campaign; 2],
        after: [Campaign; 2],
    ) -> Result<()> {
        let root = save_root().context("Trading requires saved player files")?;
        recover(game, &root)?;
        publish(game, &root, slots, before, after)?;
        recover(game, &root).context("Trade committed. Reopen Player Files to finish saving")?;
        Ok(())
    }
}

fn publish(
    game: &Game,
    root: &Path,
    slots: [usize; 2],
    before: [&Campaign; 2],
    after: [Campaign; 2],
) -> Result<()> {
    ensure!(slots[0] != slots[1], "Choose two different players");
    let mut trade = Trade {
        disc: game.library.assets.disc().image.game_id().into(),
        slots,
        generations: [0; 2],
        before: [0; 2],
        after,
    };
    for side in 0..2 {
        let (store, current) = load(game, root, slots[side])?;
        ensure!(current == *before[side], "Player changed. Reopen Trade");
        trade.generations[side] = store.generation;
        trade.before[side] = fingerprint(&current)?;
        let generation = store
            .generation
            .checked_add(1)
            .context("Save generation overflow")?;
        let story = &trade.after[side];
        story.validate(game)?;
        ensure!(
            !story.replaying()
                && rmp_serde::to_vec_named(&(generation, &trade.disc, story))?.len() + FORMAT.len() + 4
                    <= MAX as usize,
            "Cannot save trade result"
        );
    }
    let body = rmp_serde::to_vec_named(&trade)?;
    let staging = root.join("trade.tmp");
    let mut file = File::create(&staging)?;
    file.write_all(HEADER)?;
    file.write_all(&checksum(&body).to_le_bytes())?;
    file.write_all(&body)?;
    file.flush()?;
    file.sync_all()?;
    drop(file);
    let copy = read(File::open(&staging)?)?;
    ensure!(
        copy.after == trade.after
            && copy.slots == slots
            && copy.before == trade.before
            && copy.generations == trade.generations
            && copy.disc == trade.disc,
        "Trade verification failed"
    );
    let pending = root.join(PENDING);
    ensure!(!pending.try_exists()?, "Another trade is pending");
    fs::rename(staging, pending)?;
    Ok(())
}

fn read(file: File) -> Result<Trade> {
    let mut data = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut data)?;
    ensure!(
        data.starts_with(HEADER) && data.len() > HEADER.len() + 4 && data.len() as u64 <= LIMIT,
        "Incomplete trade record"
    );
    let (sum, body) = data[HEADER.len()..].split_at(4);
    ensure!(sum == checksum(body).to_le_bytes(), "Trade checksum mismatch");
    Ok(rmp_serde::from_slice(body)?)
}

pub(super) fn recover(game: &Game, root: &Path) -> Result<()> {
    let pending = root.join(PENDING);
    let file = match File::open(&pending) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        result => result?,
    };
    let trade = read(file)?;
    ensure!(
        trade.disc == game.library.assets.disc().image.game_id() && trade.slots[0] != trade.slots[1],
        "Invalid trade players or edition"
    );
    let mut writes = Vec::new();
    for (side, story) in trade.after.iter().enumerate() {
        story.validate(game)?;
        let (store, current) = load(game, root, trade.slots[side])?;
        let previous = trade.generations[side];
        if previous.checked_add(1) == Some(store.generation) && current == *story {
            continue;
        }
        ensure!(
            store.generation == previous && fingerprint(&current)? == trade.before[side],
            "Save changed outside the trade. Both files preserved"
        );
        writes.push((store, story));
    }
    for (mut store, story) in writes {
        store.write_copy(game, story, true)?;
    }
    fs::remove_file(pending)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn conflicting_guest_or_corrupt_trade_never_overwrites_the_first_player() -> Result<()> {
        let game = crate::campaign::tests::game()?;
        let root = std::env::temp_dir().join(format!(
            "capsule-trade-conflict-{}-{}",
            std::process::id(),
            crate::diagnostics::micros()
        ));
        let initial = [Campaign::new(&game, 33)?, Campaign::new(&game, 44)?];
        let (after, _) = exchange(&game, initial.each_ref(), [&[], &[Pick::Borg(1)]])?;
        let slots = [2, 3];
        for (i, player) in initial.iter().enumerate() {
            let (mut store, _) = Store::load(&game, Store::player_root(Some(root.clone()), slots[i])?)?;
            store.write(&game, player)?;
        }
        publish(&game, &root, slots, initial.each_ref(), after)?;
        let path = root.join(PENDING);
        let data = fs::read(&path)?;
        fs::write(&path, &data[..data.len() - 1])?;
        assert!(recover(&game, &root).is_err());
        assert_eq!(load(&game, &root, 2)?.1, initial[0]);
        assert_eq!(load(&game, &root, 3)?.1, initial[1]);
        fs::write(&path, &data)?;
        let (mut guest, mut changed) = load(&game, &root, 3)?;
        changed.name = "Changed".into();
        guest.write(&game, &changed)?;
        assert!(recover(&game, &root).is_err());
        assert_eq!(load(&game, &root, 2)?.1, initial[0]);
        assert_eq!(load(&game, &root, 3)?.1, changed);
        assert_eq!(fs::read(&path)?, data);
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn trade_recovery_finishes_either_half_once_and_preserves_unrelated_players() -> Result<()> {
        let game = crate::campaign::tests::game()?;
        let root = std::env::temp_dir().join(format!(
            "capsule-pair-{}-{}",
            std::process::id(),
            crate::diagnostics::micros()
        ));
        let initial = [Campaign::new(&game, 12)?, Campaign::new(&game, 21)?];
        let (after, _) = exchange(&game, [&initial[0], &initial[1]], [&[Pick::Borg(1)], &[]])?;
        for first in 0..2 {
            let root = root.join(first.to_string());
            for slot in 0..3 {
                let (mut store, _) = Store::load(&game, Store::player_root(Some(root.clone()), slot)?)?;
                store.write(&game, &initial[slot % 2])?;
            }
            let before = [&initial[0], &initial[1]];
            assert!(publish(&game, &root, [0, 0], before, after.clone()).is_err());
            fs::write(root.join("trade.tmp"), b"torn")?;
            recover(&game, &root)?;
            publish(&game, &root, [0, 1], before, after.clone())?;
            let (mut written, _) = load(&game, &root, first)?;
            written.write(&game, &after[first])?;
            let (second, _) = load(&game, &root, 1 - first)?;
            fs::write(second.path(0), b"torn")?;
            recover(&game, &root)?;
            recover(&game, &root)?;
            for (side, expected) in after.iter().enumerate() {
                let (store, saved) = load(&game, &root, side)?;
                assert_eq!(store.generation, 2);
                assert_eq!(saved, *expected);
                assert_eq!(store.read(&game, 1)?.unwrap().1, initial[side]);
            }
            assert_eq!(load(&game, &root, 2)?.1, initial[0]);
            assert!(publish(&game, &root, [0, 1], before, after.clone()).is_err());
        }
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
