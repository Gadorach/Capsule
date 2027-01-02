use super::*;
pub(super) mod trade;

pub const COLOURS: [&str; 6] = ["normal", "alternate", "gold", "silver", "crystal", "black"];
pub const BOX: usize = 200;
const CAPACITY: usize = BOX + 2000;
const CRYSTALS: usize = 1000;
const FORCES: usize = 20;
const SLOTS: usize = 30;
// stock.toml: both kinds share the last fifty acquisitions. Keep a hole
// when a copy has been inspected or removed so older items still age out.
const NEWS: usize = 50;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct PendingReward {
    reward: Reward,
    records: bool,
}

impl Reward {
    fn parts(&self, game: &Game) -> Result<u32> {
        ensure!(
            game.index.entries.contains_key(&self.borg) && COLOURS.contains(&self.colour.as_str()),
            "Unknown reward"
        );
        match self.kind {
            RewardKind::Whole => Ok(1),
            RewardKind::Part(part) => {
                let recipe = game
                    .table("borg_recipes")?
                    .values
                    .get(self.borg.as_str())
                    .and_then(toml::Value::as_table)
                    .context("Missing reward recipe")?;
                let parts = number(recipe, "parts");
                ensure!(
                    (2..=5).contains(&parts) && (1..=parts as u32).contains(&part),
                    "Invalid reward crystal"
                );
                Ok(parts as u32)
            }
            _ => anyhow::bail!("Invalid pending reward"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn warehouse_copies_and_story_levels_are_local_to_one_player() -> Result<()> {
        let game = super::super::tests::game()?;
        let mut campaign = Campaign::new(&game, 17)?;
        let first = campaign.stock.clone();
        let catalogue = Stock::catalogue(&game)?;
        assert!(catalogue.stored.len() >= 200);
        assert_eq!(campaign.stock, first);
        let id: Id = "pl0200".parse()?;
        assert!(!campaign.stock.pick_copy(&game, &id, "missing")?);
        assert_eq!(campaign.stock, first);
        assert!(campaign.stock.pick_copy(&game, &id, "normal")?);
        assert_eq!(campaign.stock.box_ids, first.box_ids);
        assert_eq!(campaign.stock.stored, [3]);
        assert!(campaign.stock.is_new(Pick::Borg(3)));
        campaign.stock.units[3].story_level = Some(6);
        let bytes = rmp_serde::to_vec_named(&campaign)?;
        let restored: Campaign = rmp_serde::from_slice(&bytes)?;
        assert!(restored.stock.valid(&game));
        let copy = &restored.stock.units[3];
        assert_eq!(copy.story_member().level, Some(6));
        assert_eq!(copy.member().level, Some(0));
        let other = Campaign::new(&game, 31)?;
        let (players, _) = trade::exchange(&game, [&restored, &other], [&[Pick::Borg(3)], &[]])?;
        assert!(players[1].stock.units[3].story_level.is_none());
        assert_eq!(players[1].stock.units[3].level, 0);
        campaign.stock.units[3].story_level = Some(10);
        assert!(!campaign.stock.valid(&game));
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn recent_copies_keep_their_age_across_inspection_removal_and_save() -> Result<()> {
        let game = super::super::tests::game()?;
        let mut stock = Stock::new(&game)?;
        assert!(!stock.is_new(Pick::Borg(0)));
        assert!(stock.is_new(Pick::Borg(1)));
        stock.recent.clear();
        // An old named save omits this field entirely.
        let mut stock: Stock = rmp_serde::from_slice(&rmp_serde::to_vec_named(&stock)?)?;
        assert!(stock.recent.is_empty());
        let part: Id = "pl0006".parse()?;
        for _ in 0..2 {
            stock.receive(&game, "pl0200".parse()?, "normal")?;
            stock.push_crystal((part.clone(), "normal".into(), 1));
        }
        stock.inspected(Pick::Borg(3));
        stock.inspected(Pick::Crystal(0));
        assert!(stock.is_new(Pick::Borg(4)) && stock.is_new(Pick::Crystal(1)));
        assert!(stock.discard(&game, 3));
        stock.remove_crystal(0);
        assert_eq!(
            stock.recent,
            [None, None, Some(Pick::Borg(3)), Some(Pick::Crystal(0))]
        );
        assert!(stock.transfer(false, 3));
        for _ in 0..NEWS - 2 {
            stock.push_crystal((part.clone(), "normal".into(), 1));
            stock.inspected(Pick::Crystal(stock.crystals.len() - 1));
        }
        assert!(stock.valid(&game));
        let mut read: Stock = rmp_serde::from_slice(&rmp_serde::to_vec_named(&stock)?)?;
        assert_eq!(read, stock);
        assert!(read.is_new(Pick::Borg(read.stored[0])));
        read.receive(&game, "pl0200".parse()?, "normal")?;
        assert!(!read.is_new(Pick::Borg(3)));
        assert!(read.is_new(Pick::Crystal(0)) && read.is_new(Pick::Borg(4)));
        read.remove_crystal(1);
        read.push_crystal((part, "normal".into(), 1));
        assert!(!read.is_new(Pick::Crystal(0)));
        assert!(read.valid(&game));
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn editor_sample_covers_the_box_with_legal_forces() -> Result<()> {
        let game = super::super::tests::game()?;
        let stock = Campaign::editor_sample(&game)?.stock;
        assert!(stock.valid(&game));
        assert_eq!(stock.box_ids.len(), BOX);
        assert_eq!(
            stock
                .units
                .iter()
                .filter_map(|u| u.icon)
                .collect::<BTreeSet<_>>()
                .len(),
            BOX
        );
        assert!(stock.forces.iter().all(|f| f.slots.len() == SLOTS));
        assert_eq!(
            stock
                .forces
                .iter()
                .flat_map(|f| &f.slots)
                .collect::<BTreeSet<_>>()
                .len(),
            BOX
        );
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn actual_replay_drop_survives_restoring_story_without_changing_records() -> Result<()> {
        let game = super::super::tests::game()?;
        let mut s = Campaign::new(&game, 43)?;
        let id = &game.missions[0];
        s.level = 2;
        s.cleared.entry(0).or_default().insert(id.clone());
        s.start_replay(&game, 0)?;
        s.fill_for_reward(&game, true)?;
        s.resolve_reward(&game, false)?;
        let recipes = &game.table("borg_recipes")?.values;
        let borg = recipes
            .iter()
            .find(|(_, recipe)| {
                recipe.get("parts").and_then(toml::Value::as_integer) == Some(2)
                    && recipe["points"][0].as_integer().is_some_and(|n| n > 0)
            })
            .context("Two-part reward")?
            .0
            .parse::<Id>()?;
        s.stock.points.push((borg.clone(), "normal".into(), u32::MAX));
        let before = s.records.clone();
        let awards = s.finish(&game, id, true, &[0], &[])?;
        assert!(awards.drops.is_empty());
        let draw = s.pending_reward().unwrap().clone();
        assert_eq!(draw.borg, borg);
        assert!(matches!(draw.kind, RewardKind::Part(1 | 2)));
        assert_eq!(s.stock.points[0].2, 0);
        s.end_replay();
        let mut restored: Campaign = rmp_serde::from_slice(&rmp_serde::to_vec_named(&s)?)?;
        restored.check_pending(&game)?;
        assert_eq!(restored.pending_reward(), Some(&draw));
        restored.stock.crystals.pop();
        restored.resolve_reward(&game, true)?;
        assert!(restored.pending_reward().is_none());
        assert_eq!(restored.records, before);
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn full_storage_keeps_reward_order_and_finishes_sets_after_making_room() -> Result<()> {
        let game = super::super::tests::game()?;
        let mut campaign = Campaign::new(&game, 12)?;
        let stock = &mut campaign.stock;
        let borg: Id = "pl0000".parse()?;
        for _ in stock.units.len()..CAPACITY {
            stock.receive(&game, borg.clone(), "normal")?;
        }
        assert_eq!((stock.box_ids.len(), stock.stored.len()), (BOX, 2000));
        let recipes = &game.table("borg_recipes")?.values;
        let pair: Id = recipes
            .iter()
            .find(|(_, v)| v.get("parts").and_then(toml::Value::as_integer) == Some(2))
            .context("Two crystals")?
            .0
            .parse()?;
        stock.crystals = vec![(pair.clone(), "normal".into(), 1); CRYSTALS];
        let mut shown = Vec::new();
        for (id, kind) in [
            (pair.clone(), RewardKind::Part(2)),
            (borg.clone(), RewardKind::Whole),
        ] {
            campaign.battle_reward(
                &game,
                Reward {
                    borg: id,
                    colour: "normal".into(),
                    kind,
                },
                &mut shown,
            )?;
        }
        assert!(shown.is_empty() && !campaign.has_room());
        assert!(campaign.resolve_reward(&game, true).is_err());
        assert_eq!(campaign.pending_reward().unwrap().kind, RewardKind::Part(2));
        campaign.stock.crystals.pop();
        assert!(campaign.has_room() && campaign.resolve_reward(&game, true)?.is_empty());
        assert_eq!(campaign.stock.crystals.len(), CRYSTALS);
        assert!(!campaign.has_room());
        assert_eq!(campaign.pending_reward().unwrap().kind, RewardKind::Whole);
        campaign.resolve_reward(&game, false)?;
        assert!(campaign.pending_reward().is_none());
        assert_eq!((campaign.records.parts, campaign.records.borgs), (1, 0));
        assert!(campaign.stock.discard(&game, CAPACITY - 1));
        let drops = campaign.rewards(&game, &game.missions[0], &[])?;
        assert_eq!(drops.len(), 1);
        assert_eq!(drops[0].kind, RewardKind::Combined(2));
        assert_eq!(campaign.stock.units.last().unwrap().borg, pair);
        assert_eq!(campaign.stock.crystals.len(), CRYSTALS - 2);
        assert!(campaign.stock.valid(&game));
        Ok(())
    }
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn force_management_tracks_each_copy_and_preserves_history() -> Result<()> {
        let game = super::super::tests::game()?;
        let mut s = Stock::new(&game)?;
        s.receive(&game, "pl0000".parse()?, "normal")?;
        s.units[3].teach(&game, 10)?;
        s.forces[1].name = "Reserve".into();
        assert!(s.insert(3, 0) && s.insert(1, 1) && s.copy_force());
        assert_eq!((s.active, s.slots()), (1, &[3, 1, 0][..]));
        assert_eq!(s.forces[1].name, "Reserve");
        s.disband();
        assert!(!s.copy_force());
        assert_eq!(s.forces[0].slots, [3, 1, 0]);
        s.active = 0;
        assert!(s.copy_force());
        assert_eq!(s.memberships(1), 2);
        assert!(!s.transfer(false, 1));
        assert!(s.store_assigned(1));
        assert_eq!(s.stored, [1]);
        assert_eq!(s.slots(), [3, 0]);
        assert!(s.valid(&game));
        assert!(!s.discard(&game, 0));
        assert!(s.transfer(false, 1));
        s.owned.clear();
        assert!(s.discard(&game, 1));
        assert!(s.owned.contains(&("pl0000".parse()?, "normal".into())));
        assert_eq!(s.stored, [1]);
        assert_eq!(s.box_ids, [0, 2]);
        assert_eq!(s.slots(), [2, 0]);
        assert_eq!(s.forces[0].slots, [2, 0]);
        assert_eq!(s.units[2].experience, 10);
        assert!(s.valid(&game));
        assert!(s.transfer(true, 0));
        s.power_up(&game)?;
        assert!(!s.discard(&game, 0));
        assert!(s.discard(&game, 2) && s.valid(&game));
        assert_eq!(s.slots(), [0]);
        for _ in 2..FORCES {
            assert!(s.copy_force());
        }
        assert!(!s.copy_force());
        assert!(s.valid(&game));
        Ok(())
    }
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn duplicates_crystals_and_slot_limits() -> Result<()> {
        let game = super::super::tests::game()?;
        let mut s = Stock::new(&game)?;
        let borg: Id = "pl0000".parse()?;
        let mut receipts = Vec::new();
        for part in [1, 1, 2] {
            receipts.extend(s.gain(&game, borg.clone(), "normal", part, 2)?);
        }
        assert_eq!(
            receipts.iter().map(|r| r.kind).collect::<Vec<_>>(),
            [
                RewardKind::Part(1),
                RewardKind::Part(1),
                RewardKind::Part(2),
                RewardKind::Combined(2)
            ]
        );
        assert_eq!(s.units.len(), 4);
        assert_eq!(s.crystals, [(borg, "normal".to_owned(), 1)]);
        s.units[3].teach(&game, 10)?;
        assert_eq!(s.units[3].level, 1);
        assert_eq!(s.units[1].level, 0);
        for _ in 4..31 {
            s.box_ids.push(s.units.len());
            s.units.push(s.units[1].clone());
        }
        for i in 1..30 {
            assert!(s.insert(i, i));
        }
        assert!(!s.insert(30, 30));
        s.active = 19;
        assert!(s.insert(1, 0) && s.insert(3, 1));
        assert_eq!(s.paid(300), [1, 3]);
        assert_eq!(s.forces[0].slots.len(), 30);
        assert!(s.valid(&game));
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn story_gifts_have_their_own_place_in_the_dialogue() -> Result<()> {
        let game = super::super::tests::game()?;
        let mut s = Campaign::new(&game, 5)?;
        let steps = &game.library.missions[&"mission_024".parse()?].after_win;
        let awards = s.steps(&game, steps)?;
        let step = steps
            .iter()
            .position(|s| s.act == "power_up")
            .context("Power up")?;
        assert_eq!(awards[&step][0].kind, RewardKind::PowerUp);
        assert_eq!(awards[&step][0].borg.as_str(), "pl0629");
        assert_eq!(s.stock.units[0].borg, awards[&step][0].borg);
        assert_eq!(s.stock.slots(), [0]);
        let steps = &game.library.missions[&"mission_174".parse()?].after_win;
        let gifts = s.steps(&game, steps)?;
        let step = steps
            .iter()
            .position(|s| s.act == "give_borg")
            .context("Borg gift")?;
        assert_eq!(gifts[&step][0].kind, RewardKind::Whole);
        assert_eq!(s.stock.units.last().unwrap().colour, gifts[&step][0].colour);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Owned {
    pub borg: Id,
    pub colour: String,
    pub level: usize,
    // A local Story override leaves the earned level and experience intact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub story_level: Option<usize>,
    pub experience: u32,
    pub cost: u32,
    pub icon: Option<usize>,
}
impl Owned {
    fn new(game: &Game, borg: Id, colour: &str) -> Result<Self> {
        let data = game.index.borg(&borg)?;
        let cost = *data
            .energy_cost
            .get(colour)
            .with_context(|| format!("Missing cost for {borg} {colour}"))?;
        Ok(Self {
            borg,
            colour: colour.into(),
            level: 0,
            story_level: None,
            experience: 0,
            cost,
            icon: data.icon.map(|i| i.piece),
        })
    }
    pub fn member(&self) -> SquadMember {
        SquadMember {
            borg: self.borg.clone(),
            colour: Some(self.colour.clone()),
            level: Some(self.level as i32),
            health: None,
        }
    }
    pub fn story_member(&self) -> SquadMember {
        let mut member = self.member();
        member.level = Some(self.story_level.unwrap_or(self.level) as i32);
        member
    }
    pub(super) fn teach(&mut self, game: &Game, points: u32) -> Result<()> {
        let levels = game.index.borg(&self.borg)?.experience;
        self.experience = self.experience.saturating_add(points);
        while levels
            .get(self.level)
            .is_some_and(|&next| self.experience >= next)
        {
            self.level += 1;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Force {
    pub name: String,
    pub slots: Vec<usize>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stock {
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub seen: BTreeSet<(Id, String)>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub owned: BTreeSet<(Id, String)>,
    // Shared indices identify individual copies. Only a permanent discard
    // compacts this vector, updating every reference in the same operation.
    pub units: Vec<Owned>,
    pub box_ids: Vec<usize>,
    pub stored: Vec<usize>,
    pub forces: Vec<Force>,
    pub active: usize,
    pub crystals: Vec<(Id, String, u32)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    recent: Vec<Option<Pick>>,
    points: Vec<(Id, String, u32)>,
}
#[cfg(any(test, vita_debugger, feature = "preview"))]
impl Campaign {
    pub(crate) fn editor_sample(game: &Game) -> Result<Self> {
        let mut c = Self::new(game, 4)?;
        let s = &mut c.stock;
        let mut pictures: BTreeSet<_> = s.units.iter().filter_map(|u| u.icon).collect();
        for id in &game.roster {
            let Some(&icon) = game.index.icons.get(id) else {
                continue;
            };
            if !pictures.insert(icon) {
                continue;
            }
            s.box_ids.push(s.units.len());
            s.units.push(Owned {
                borg: id.clone(),
                colour: "normal".into(),
                level: 0,
                story_level: None,
                experience: 0,
                cost: game.index.normal_cost(id)?,
                icon: Some(icon),
            });
            if s.units.len() == BOX {
                break;
            }
        }
        ensure!(
            s.units.len() == BOX,
            "Incomplete test inventory: {} copies",
            s.units.len()
        );
        for (i, force) in s.forces.iter_mut().enumerate() {
            force.name = format!("Force {}", i + 1);
            force.slots = (0..SLOTS).map(|j| (i * BOX / FORCES + j) % BOX).collect();
        }
        Ok(c)
    }
}

impl Stock {
    /// The picker uses the warehouse renderer with its own stock. Opening
    /// or browsing it cannot change the current player's discoveries.
    pub(crate) fn catalogue(game: &Game) -> Result<Self> {
        let mut list = Self::new(game)?;
        list.recent.clear();
        list.units.clear();
        list.box_ids.clear();
        list.forces[0].slots.clear();
        for row in &game.table("borg_list")?.rows {
            let id: Id = row["borg"].clone().try_into()?;
            if !game.roster.contains(&id) {
                continue;
            }
            let Some(&icon) = game.index.icons.get(&id) else {
                continue;
            };
            list.stored.push(list.units.len());
            list.units.push(Owned {
                cost: game.index.normal_cost(&id)?,
                borg: id,
                colour: "normal".into(),
                level: 0,
                story_level: None,
                experience: 0,
                icon: Some(icon),
            });
        }
        ensure!(!list.stored.is_empty(), "No available borgs");
        Ok(list)
    }
    pub(crate) fn pick_copy(&mut self, game: &Game, id: &Id, colour: &str) -> Result<bool> {
        if self.stored.len() >= 2000
            || self.units.len() >= CAPACITY
            || !COLOURS.contains(&colour)
            || !game.index.icons.contains_key(id)
            || !game.index.collection.contains_key(id)
        {
            return Ok(false);
        }
        let data = game.index.borg(id)?;
        if !data.energy_cost.contains_key(colour) || data.health_at(colour, 0).is_none() {
            return Ok(false);
        }
        let unit = Owned::new(game, id.clone(), colour)?;
        let index = self.units.len();
        self.owned.insert((id.clone(), colour.to_owned()));
        self.units.push(unit);
        self.stored.push(index);
        self.received(Pick::Borg(index));
        Ok(true)
    }
    fn received(&mut self, item: Pick) {
        if self.recent.len() == NEWS {
            self.recent.remove(0);
        }
        self.recent.push(Some(item));
    }
    pub fn is_new(&self, item: Pick) -> bool {
        self.recent.contains(&Some(item))
    }
    pub fn inspected(&mut self, item: Pick) {
        for n in &mut self.recent {
            if *n == Some(item) {
                *n = None;
            }
        }
    }
    fn compact_news(&mut self, item: Pick) {
        self.inspected(item);
        for n in self.recent.iter_mut().flatten() {
            match (n, item) {
                (Pick::Borg(i), Pick::Borg(j)) | (Pick::Crystal(i), Pick::Crystal(j)) if *i > j => *i -= 1,
                _ => (),
            }
        }
    }
    pub fn remove_crystal(&mut self, i: usize) {
        self.crystals.remove(i);
        self.compact_news(Pick::Crystal(i));
    }
    pub(crate) fn push_crystal(&mut self, item: (Id, String, u32)) {
        self.received(Pick::Crystal(self.crystals.len()));
        self.crystals.push(item);
    }
    pub(super) fn new(game: &Game) -> Result<Self> {
        let mut stock = Self {
            seen: Default::default(),
            owned: Default::default(),
            units: vec![],
            box_ids: vec![],
            stored: vec![],
            forces: vec![Force::default(); FORCES],
            active: 0,
            crystals: vec![],
            recent: vec![],
            points: vec![],
        };
        for id in ["pl0615", "pl0000", "pl0100"] {
            stock.receive(game, id.parse()?, "normal")?;
        }
        stock.forces[0].name = game
            .field("first_force_name", 0, "text")?
            .get("en")
            .and_then(|v| v.as_str())
            .unwrap_or("G RED FORCE")
            .into();
        stock.forces[0].slots.push(0);
        // In a fresh box G RED is already in the first force.
        stock.inspected(Pick::Borg(0));
        Ok(stock)
    }
    pub(super) fn valid(&self, game: &Game) -> bool {
        let n = self.units.len();
        let all = self.box_ids.iter().chain(&self.stored);
        n > 0
            && self.recent.len() <= NEWS
            && self.recent.iter().flatten().all(|p| match *p {
                Pick::Borg(i) => i < n,
                Pick::Crystal(i) => i < self.crystals.len(),
            })
            && n <= CAPACITY
            && self.box_ids.len() <= BOX
            && self.stored.len() <= 2000
            && self
                .seen
                .iter()
                .chain(&self.owned)
                .all(|(id, colour)| game.index.entries.contains_key(id) && COLOURS.contains(&colour.as_str()))
            && self.box_ids.len() + self.stored.len() == n
            && all.clone().all(|&i| i < n)
            && all.collect::<BTreeSet<_>>().len() == n
            && self.units.iter().all(|u| {
                game.index.entries.contains_key(&u.borg)
                    && COLOURS.contains(&u.colour.as_str())
                    && u.level <= 9
                    && u.story_level.is_none_or(|level| level <= 9)
                    && u.cost <= 9999
            })
            && self.forces.len() == FORCES
            && self.active < FORCES
            && self.forces.iter().all(|f| {
                f.name.len() <= 64
                    && f.slots.len() <= SLOTS
                    && f.slots.iter().all(|i| self.box_ids.contains(i))
                    && f.slots.iter().collect::<BTreeSet<_>>().len() == f.slots.len()
            })
            && self.crystals.len() <= CRYSTALS
            && self
                .crystals
                .iter()
                .chain(&self.points)
                .all(|(id, c, _)| game.index.entries.contains_key(id) && COLOURS.contains(&c.as_str()))
    }
    pub fn slots(&self) -> &[usize] {
        &self.forces[self.active].slots
    }
    pub fn cost(&self) -> u32 {
        self.slots().iter().map(|&i| self.units[i].cost).sum()
    }
    pub fn paid(&self, limit: u32) -> &[usize] {
        self.paid_at(self.active, limit)
    }
    pub fn paid_at(&self, force: usize, limit: u32) -> &[usize] {
        let slots = &self.forces[force].slots;
        &slots[..self.paid_count(slots, limit)]
    }
    pub fn paid_count(&self, slots: &[usize], limit: u32) -> usize {
        let mut left = limit;
        slots
            .iter()
            .take_while(|&&i| {
                let cost = self.units[i].cost;
                if left == 0 || cost > left {
                    return false;
                }
                left -= cost;
                true
            })
            .count()
    }
    pub fn insert(&mut self, id: usize, at: usize) -> bool {
        if !self.box_ids.contains(&id) || self.slots().contains(&id) || self.slots().len() >= SLOTS {
            return false;
        }
        let slots = &mut self.forces[self.active].slots;
        slots.insert(at.min(slots.len()), id);
        self.inspected(Pick::Borg(id));
        true
    }
    pub fn remove(&mut self, pos: usize) -> bool {
        if pos >= self.slots().len() {
            return false;
        }
        self.forces[self.active].slots.remove(pos);
        true
    }
    pub fn reorder(&mut self, from: usize, to: usize) -> bool {
        if from >= self.slots().len() || to >= self.slots().len() {
            return false;
        }
        let slots = &mut self.forces[self.active].slots;
        let id = slots.remove(from);
        slots.insert(to, id);
        true
    }
    pub fn transfer(&mut self, stored: bool, pos: usize) -> bool {
        if stored {
            if self.box_ids.len() >= BOX || pos >= self.stored.len() {
                return false;
            }
            self.box_ids.push(self.stored.remove(pos));
        } else {
            if self.stored.len() >= 2000
                || pos >= self.box_ids.len()
                || self.forces.iter().any(|f| f.slots.contains(&self.box_ids[pos]))
            {
                return false;
            }
            self.stored.push(self.box_ids.remove(pos));
        }
        true
    }
    pub fn copy_force(&mut self) -> bool {
        if self.slots().is_empty() {
            return false;
        }
        let Some(dest) = self.forces.iter().position(|f| f.slots.is_empty()) else {
            return false;
        };
        self.forces[dest].slots = self.slots().to_vec();
        self.active = dest;
        true
    }
    pub fn disband(&mut self) {
        self.forces[self.active].slots.clear();
    }
    pub fn memberships(&self, id: usize) -> usize {
        self.forces.iter().filter(|f| f.slots.contains(&id)).count()
    }
    fn leave_forces(&mut self, id: usize) {
        for f in &mut self.forces {
            f.slots.retain(|&i| i != id);
        }
    }
    // Use this only after the player agrees to remove the unit from all
    // lineups. Check capacity before changing any of them.
    pub fn store_assigned(&mut self, id: usize) -> bool {
        let Some(pos) = self.box_ids.iter().position(|&i| i == id) else {
            return false;
        };
        if self.stored.len() >= 2000 {
            return false;
        }
        self.leave_forces(id);
        self.transfer(false, pos)
    }
    pub fn can_discard(&self, game: &Game, id: usize) -> bool {
        let Some(unit) = self.units.get(id) else {
            return false;
        };
        self.units.len() > 1
            && game
                .table("stock")
                .ok()
                .and_then(|t| t.values.get("never_thrown"))
                .and_then(|v| v.as_array())
                .is_some_and(|protected| !protected.iter().any(|v| v.as_str() == Some(unit.borg.as_str())))
    }
    pub fn discard(&mut self, game: &Game, id: usize) -> bool {
        if !self.can_discard(game, id) {
            return false;
        }
        self.leave_forces(id);
        self.box_ids.retain(|&i| i != id);
        self.stored.retain(|&i| i != id);
        let unit = self.units.remove(id);
        self.compact_news(Pick::Borg(id));
        // Older saves recover this from inventory; keep the discovery after
        // the last physical copy leaves the box.
        self.owned.insert((unit.borg, unit.colour));
        for i in self
            .box_ids
            .iter_mut()
            .chain(&mut self.stored)
            .chain(self.forces.iter_mut().flat_map(|f| &mut f.slots))
        {
            if *i > id {
                *i -= 1;
            }
        }
        true
    }
    pub(super) fn owns(&self, id: &str, colour: i64) -> bool {
        self.units.iter().any(|u| {
            u.borg.as_str() == id && (colour < 0 || COLOURS.get(colour as usize) == Some(&u.colour.as_str()))
        })
    }
    fn receive(&mut self, game: &Game, borg: Id, colour: &str) -> Result<()> {
        if self.units.len() == CAPACITY {
            return Ok(());
        }
        let unit = Owned::new(game, borg, colour)?;
        self.owned.insert((unit.borg.clone(), unit.colour.clone()));
        let dest = if self.box_ids.len() < BOX {
            &mut self.box_ids
        } else {
            &mut self.stored
        };
        dest.push(self.units.len());
        self.received(Pick::Borg(self.units.len()));
        self.units.push(unit);
        Ok(())
    }
    pub(super) fn power_up(&mut self, game: &Game) -> Result<Vec<Reward>> {
        if let Some(unit) = self.units.iter_mut().find(|u| u.borg.as_str() == "pl0615") {
            self.owned.insert((unit.borg.clone(), unit.colour.clone()));
            *unit = Owned::new(game, "pl0629".parse()?, &unit.colour)?;
            self.owned.insert((unit.borg.clone(), unit.colour.clone()));
            return Ok(vec![Reward {
                borg: unit.borg.clone(),
                colour: unit.colour.clone(),
                kind: RewardKind::PowerUp,
            }]);
        }
        Ok(vec![])
    }
    fn gain(&mut self, game: &Game, id: Id, colour: &str, part: u32, parts: u32) -> Result<Vec<Reward>> {
        let mut gains = vec![];
        let reward = |kind| Reward {
            borg: id.clone(),
            colour: colour.to_owned(),
            kind,
        };
        if parts <= 1 {
            if self.units.len() < CAPACITY {
                self.receive(game, id.clone(), colour)?;
                gains.push(reward(RewardKind::Whole));
            }
            return Ok(gains);
        }
        if self.crystals.len() < CRYSTALS {
            self.push_crystal((id.clone(), colour.into(), part));
            gains.push(reward(RewardKind::Part(part)));
        }
        self.combine(game, &id, colour, parts, &mut gains)?;
        Ok(gains)
    }
    fn combine(
        &mut self,
        game: &Game,
        id: &Id,
        colour: &str,
        parts: u32,
        gains: &mut Vec<Reward>,
    ) -> Result<()> {
        ensure!((2..=5).contains(&parts), "Invalid crystal count");
        while self.units.len() < CAPACITY {
            let Some(mut positions) = (1..=parts)
                .map(|p| {
                    self.crystals
                        .iter()
                        .position(|(b, c, n)| b == id && c == colour && *n == p)
                })
                .collect::<Option<Vec<_>>>()
            else {
                break;
            };
            self.receive(game, id.clone(), colour)?;
            gains.push(Reward {
                borg: id.clone(),
                colour: colour.into(),
                kind: RewardKind::Combined(parts),
            });
            positions.sort_unstable();
            for i in positions.into_iter().rev() {
                self.remove_crystal(i);
            }
        }
        Ok(())
    }
    // A complete set can wait when the box and warehouse are both full.
    // Check again on the next victory even if it drops a different borg.
    fn complete_sets(&mut self, game: &Game, gains: &mut Vec<Reward>) -> Result<()> {
        if self.units.len() >= CAPACITY || self.crystals.len() < 2 {
            return Ok(());
        }
        let recipes = &game.table("borg_recipes")?.values;
        let mut sets = BTreeMap::new();
        for (id, colour, part) in &self.crystals {
            if let Some(i) = COLOURS.iter().position(|&c| c == colour)
                && (1..=5).contains(part)
            {
                *sets.entry((id.clone(), i)).or_insert(0u32) |= 1 << (part - 1);
            }
        }
        for ((id, i), mask) in sets {
            if self.units.len() == CAPACITY {
                break;
            }
            let Some(recipe) = recipes.get(id.as_str()).and_then(toml::Value::as_table) else {
                continue;
            };
            let n = number(recipe, "parts") as u32;
            if (2..=5).contains(&n) && mask & ((1 << n) - 1) == (1 << n) - 1 {
                self.combine(game, &id, COLOURS[i], n, gains)?;
            }
        }
        Ok(())
    }
    fn fits(&self, reward: &Reward) -> bool {
        match reward.kind {
            RewardKind::Part(_) => self.crystals.len() < CRYSTALS,
            _ => self.units.len() < CAPACITY,
        }
    }
}
impl Campaign {
    #[cfg(any(test, all(feature = "preview", not(target_os = "vita"))))]
    pub(crate) fn fill_for_reward(&mut self, game: &Game, crystal: bool) -> Result<()> {
        let (borg, kind) = if crystal {
            let pair = game
                .table("borg_recipes")?
                .values
                .iter()
                .find(|(_, recipe)| recipe.get("parts").and_then(toml::Value::as_integer) == Some(2))
                .context("No two-part recipe")?
                .0
                .parse::<Id>()?;
            self.stock.crystals = vec![(pair.clone(), "normal".into(), 1); CRYSTALS];
            (pair, RewardKind::Part(1))
        } else {
            for _ in self.stock.units.len()..CAPACITY {
                self.stock.receive(game, "pl0000".parse()?, "normal")?;
            }
            ("pl0100".parse()?, RewardKind::Whole)
        };
        self.battle_reward(
            game,
            Reward {
                borg,
                kind,
                colour: "normal".into(),
            },
            &mut vec![],
        )?;
        ensure!(!self.has_room(), "Reward should not fit");
        Ok(())
    }

    pub(super) fn check_pending(&self, game: &Game) -> Result<()> {
        ensure!(
            self.unplaced.len() <= self.stock.points.len() + 1,
            "Too many pending rewards"
        );
        for entry in &self.unplaced {
            entry.reward.parts(game)?;
        }
        Ok(())
    }
    pub fn pending_reward(&self) -> Option<&Reward> {
        self.unplaced.front().map(|item| &item.reward)
    }
    pub fn has_room(&self) -> bool {
        self.pending_reward().is_none_or(|item| self.stock.fits(item))
    }
    fn battle_reward(&mut self, game: &Game, item: Reward, gains: &mut Vec<Reward>) -> Result<()> {
        if !self.unplaced.is_empty() || !self.stock.fits(&item) {
            self.unplaced.push_back(PendingReward {
                reward: item,
                records: !self.replaying(),
            });
        } else {
            gains.extend(self.place(game, &item)?);
        }
        Ok(())
    }
    fn place(&mut self, game: &Game, item: &Reward) -> Result<Vec<Reward>> {
        let part = match item.kind {
            RewardKind::Part(n) => n,
            _ => 0,
        };
        self.stock
            .gain(game, item.borg.clone(), &item.colour, part, item.parts(game)?)
    }
    pub fn resolve_reward(&mut self, game: &Game, keep: bool) -> Result<Vec<Reward>> {
        let entry = self.unplaced.front().context("No pending reward")?.clone();
        let mut made = Vec::new();
        if keep {
            ensure!(self.has_room(), "Reward still needs a place");
            made = self.place(game, &entry.reward)?;
        }
        if self.unplaced.len() == 1 {
            self.stock.complete_sets(game, &mut made)?;
        }
        if entry.records {
            self.records.gain(&made);
        }
        self.unplaced.pop_front();
        // The reward itself was shown before asking. Only the combinations
        // that became possible after visiting Force Edit still need a scene.
        made.retain(|item| matches!(item.kind, RewardKind::Combined(_)));
        Ok(made)
    }
    pub(super) fn gift(&mut self, game: &Game, step: &StoryStep) -> Result<Vec<Reward>> {
        let v = &step.values;
        let id = text(v, "borg");
        let colour = *COLOURS.get(number(v, "colour") as usize).context("Gift colour")?;
        let recipe = game
            .table("borg_recipes")?
            .values
            .get(id)
            .and_then(|v| v.as_table());
        let parts = if step.act == "give_part" {
            recipe.map_or(1, |r| number(r, "parts") as u32)
        } else {
            1
        };
        let mut part = number(v, "part") as u32;
        if parts > 1 && part == 0 {
            part = self.draw(parts) + 1;
        }
        self.stock.gain(game, id.parse()?, colour, part, parts)
    }
    pub(super) fn rewards(&mut self, game: &Game, id: &Id, defeated: &[(Id, String)]) -> Result<Vec<Reward>> {
        let mut gains = vec![];
        let recipes = &game.table("borg_recipes")?.values;
        for (borg, colour) in defeated {
            if !recipes.contains_key(borg.as_str()) {
                continue;
            }
            let points = self.draw(16) + 1;
            if let Some((_, _, total)) = self
                .stock
                .points
                .iter_mut()
                .find(|(b, c, _)| b == borg && c == colour)
            {
                *total = total.saturating_add(points);
            } else {
                self.stock.points.push((borg.clone(), colour.clone(), points));
            }
        }
        for i in 0..self.stock.points.len() {
            let (borg, colour, total) = &self.stock.points[i];
            let Some(recipe) = recipes.get(borg.as_str()).and_then(|r| r.as_table()) else {
                continue;
            };
            let Some(index) = COLOURS.iter().position(|&c| c == colour) else {
                continue;
            };
            let needed = recipe["points"][index].as_integer().context("Reward threshold")?;
            if needed <= 0 || *total < needed as u32 {
                continue;
            }
            let (borg, colour) = (borg.clone(), colour.clone());
            let parts = number(recipe, "parts") as u32;
            let part = if parts > 1 { self.draw(parts) + 1 } else { 0 };
            self.stock.points[i].2 = 0;
            let kind = if parts > 1 {
                RewardKind::Part(part)
            } else {
                RewardKind::Whole
            };
            self.battle_reward(game, Reward { borg, colour, kind }, &mut gains)?;
        }
        if !self.replaying()
            && self.level >= 2
            && matches!(
                id.as_str(),
                "mission_022" | "mission_137" | "mission_163" | "mission_164"
            )
        {
            let colour = [0, 0, 0, 1, 4, 3, 2, 5][self.level as usize];
            for borg in ["pl0615", "pl0629"]
                .into_iter()
                .take(if self.level >= 4 { 2 } else { 1 })
            {
                if !self.stock.owns(borg, colour) {
                    self.battle_reward(
                        game,
                        Reward {
                            borg: borg.parse()?,
                            colour: COLOURS[colour as usize].into(),
                            kind: RewardKind::Whole,
                        },
                        &mut gains,
                    )?;
                    break;
                }
            }
        }
        if self.unplaced.is_empty() {
            self.stock.complete_sets(game, &mut gains)?;
        }
        Ok(gains)
    }
}
