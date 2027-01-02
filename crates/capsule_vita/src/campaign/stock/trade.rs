//! Local exchange follows trade_lists and trade_exchange. Picks identify
//! individual copies in the original stocks, even for identical crystals.
use super::*;

pub(crate) const MAX_OFFER: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) enum Pick {
    Borg(usize),
    Crystal(usize),
}

impl Pick {
    pub(crate) fn available(self, game: &Game, stock: &Stock) -> bool {
        match self {
            Self::Borg(i) => {
                stock.can_discard(game, i) && !stock.forces.iter().any(|force| force.slots.contains(&i))
            }
            Self::Crystal(i) => i < stock.crystals.len(),
        }
    }
}

/// Prepare both inventories without changing either saved player.
pub(crate) fn exchange(
    game: &Game,
    players: [&Campaign; 2],
    picks: [&[Pick]; 2],
) -> Result<([Campaign; 2], [Vec<Reward>; 2])> {
    ensure!(
        picks.iter().any(|list| !list.is_empty()),
        "Choose something to trade"
    );
    for (player, list) in players.iter().zip(picks) {
        ensure!(
            !player.replaying() && player.pending_reward().is_none() && player.pending_ending.is_none(),
            "Finish the pending Story result first"
        );
        ensure!(
            list.len() <= MAX_OFFER && list.iter().collect::<BTreeSet<_>>().len() == list.len(),
            "Invalid trade offer"
        );
        ensure!(
            list.iter().all(|p| p.available(game, &player.stock)),
            "Unavailable trade item"
        );
    }
    let mut next = players.map(Clone::clone);
    let mut rewards = [vec![], vec![]];
    for side in 0..2 {
        let stock = &mut next[side].stock;
        let mut removed = picks[side].to_vec();
        // Removing an item compacts the corresponding vector.
        removed.sort_unstable();
        for pick in removed.into_iter().rev() {
            match pick {
                Pick::Borg(i) => ensure!(stock.discard(game, i), "Cannot give the last fighter"),
                Pick::Crystal(i) => {
                    stock.remove_crystal(i);
                }
            }
        }
        let other = &players[1 - side].stock;
        for &pick in picks[1 - side] {
            match pick {
                Pick::Borg(i) => {
                    ensure!(
                        stock.units.len() < CAPACITY,
                        "{} has no fighter space",
                        players[side].name
                    );
                    let unit = &other.units[i];
                    stock.receive(game, unit.borg.clone(), &unit.colour)?;
                    let added = stock.units.last_mut().context("Missing traded fighter")?;
                    added.level = unit.level;
                    added.experience = unit.experience;
                }
                Pick::Crystal(i) => {
                    ensure!(
                        stock.crystals.len() < CRYSTALS,
                        "{} has no crystal space",
                        players[side].name
                    );
                    stock.push_crystal(other.crystals[i].clone());
                }
            }
        }
        stock.complete_sets(game, &mut rewards[side])?;
        ensure!(stock.valid(game), "Invalid inventory after trade");
    }
    Ok((next, rewards))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn trade_protects_forces_and_handles_duplicates_experience_and_sets() -> Result<()> {
        let game = crate::campaign::tests::game()?;
        let mut a = Campaign::new(&game, 17)?;
        let mut b = Campaign::new(&game, 42)?;
        let id: Id = "pl0200".parse()?;
        a.stock.receive(&game, id.clone(), "normal")?;
        a.stock.receive(&game, id.clone(), "normal")?;
        a.stock.units[3].level = 4;
        a.stock.units[3].experience = 900;
        a.stock.forces[19].slots.push(4);
        a.stock.forces[0].slots.clear();
        assert!(!Pick::Borg(0).available(&game, &a.stock));
        assert!(!Pick::Borg(4).available(&game, &a.stock));
        assert!(a.stock.transfer(false, 3));
        let pair: Id = game
            .table("borg_recipes")?
            .values
            .iter()
            .find(|(id, r)| {
                r.get("parts").and_then(toml::Value::as_integer) == Some(2)
                    && id
                        .parse::<Id>()
                        .is_ok_and(|id| game.index.entries.contains_key(&id))
            })
            .context("Two-part borg")?
            .0
            .parse()?;
        a.stock.push_crystal((pair.clone(), "normal".into(), 1));
        for _ in 0..2 {
            b.stock.push_crystal((pair.clone(), "normal".into(), 2));
        }
        b.stock.inspected(Pick::Crystal(0));
        let before = [a.clone(), b.clone()];
        let (after, rewards) = exchange(&game, [&a, &b], [&[Pick::Borg(3)], &[Pick::Crystal(1)]])?;
        assert_eq!(after[0].stock.forces[19].slots, [3]);
        assert_eq!(after[0].stock.units[3].level, 0);
        assert_eq!(after[0].stock.units.last().unwrap().borg, pair);
        assert_eq!(after[1].stock.units.last(), Some(&a.stock.units[3]));
        assert!(after[0].stock.crystals.is_empty());
        assert_eq!(after[1].stock.crystals.len(), 1);
        assert!(!after[1].stock.is_new(Pick::Crystal(0)));
        assert!(after[1].stock.is_new(Pick::Borg(3)));
        assert!(!after[0].stock.is_new(Pick::Crystal(0)));
        assert!(after[0].stock.is_new(Pick::Borg(4)));
        assert_eq!(rewards[0].len(), 1);
        assert!(exchange(&game, [&a, &b], [&[], &[]]).is_err());
        assert!(exchange(&game, [&a, &b], [&[Pick::Borg(3); 2], &[]]).is_err());
        assert!(exchange(&game, [&a, &b], [&[Pick::Borg(4)], &[]]).is_err());
        assert!(exchange(&game, [&a, &b], [&[], &[Pick::Crystal(1)]]).is_ok());
        assert_eq!([a.clone(), b.clone()], before);
        a.stock.crystals.resize(CRYSTALS, (pair, "normal".into(), 1));
        assert!(exchange(&game, [&a, &b], [&[], &[Pick::Crystal(0)]]).is_err());
        assert!(exchange(&game, [&a, &b], [&[Pick::Crystal(1)], &[Pick::Crystal(0)]]).is_ok());
        Ok(())
    }
}
