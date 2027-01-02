//! Native counterpart of campaign_rules and campaign_steps. The saved
//! counters refer to disc definition names, independent of menu ordering.
use crate::game::Game;
use anyhow::{Context, Result, ensure};
use capsule_content::definition::{
    battle::{BattlePlan, ColourDraw, SquadMember, WaveAct},
    campaign::{Condition, MissionDefinition, StoryStep},
    common::DefinitionId as Id,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod records;
mod replay;
mod save;
mod stock;
pub use save::Store;
pub(crate) use save::save_root;
pub(crate) use stock::trade::{MAX_OFFER, Pick, exchange};
pub use stock::{COLOURS, Stock};

/// A reward to show, either received or waiting for a place in stock.
/// A final crystal and the borg it completes have separate presentations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reward {
    pub borg: Id,
    pub colour: String,
    pub kind: RewardKind,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum RewardKind {
    Whole,
    Part(u32),
    Combined(u32),
    PowerUp,
}
pub type Gifts = BTreeMap<usize, Vec<Reward>>;
pub struct Awards {
    pub drops: Vec<Reward>,
    pub gifts: Gifts,
}

pub fn number(values: &toml::Table, key: &str) -> i64 {
    values.get(key).and_then(|v| v.as_integer()).unwrap_or_default()
}
fn text<'a>(values: &'a toml::Table, key: &str) -> &'a str {
    values.get(key).and_then(|v| v.as_str()).unwrap_or_default()
}
#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
struct Progress {
    open: bool,
    done: bool,
    delay: u32,
    wins: u32,
    losses: u32,
    tries: u32,
    closing: u32,
    listed: u32,
    finished: u32,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Campaign {
    pub stock: Stock,
    // The completed battle is saved before the player gets to make room.
    // Preserve the actual draws, including the distinction between ordinary
    // Story rewards and those from a Special replay.
    #[serde(default, skip_serializing_if = "std::collections::VecDeque::is_empty")]
    unplaced: std::collections::VecDeque<stock::PendingReward>,
    pub begun: bool,
    pub over: bool,
    /// The last victory is already saved; resume its presentation without
    /// awarding the battle or its inventory receipts again.
    #[serde(default)]
    pub pending_ending: Option<Id>,
    pub name: String,
    pub level: u32,
    #[serde(default)]
    clears: u32,
    #[serde(default)]
    companions: BTreeSet<usize>,
    #[serde(skip)]
    replay: Option<replay::Resume>,
    pub battles: u32,
    pub losses: u32,
    #[serde(default)]
    pub records: records::Records,
    pub score: u32,
    pub energy: u32,
    limit: u32,
    pub builds_force: bool,
    #[serde(default)]
    pub learned_force: bool,
    pub place: usize,
    #[serde(default = "first_place")]
    pub home: usize,
    previous: usize,
    pub places: BTreeSet<usize>,
    pub looks: BTreeMap<usize, usize>,
    pub time: usize,
    pub music: u32,
    pub ally: usize,
    joined: BTreeSet<usize>,
    squads: BTreeMap<String, usize>,
    missions: BTreeMap<String, Progress>,
    events: BTreeMap<String, Progress>,
    pub cleared: BTreeMap<u32, BTreeSet<Id>>,
    // Restarting resets loss counts. Retain those stages just as the
    // desktop stock does, even if the player never won the mission.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    past_stages: BTreeSet<u32>,
    rng: u32,
}

fn first_place() -> usize {
    10
}

impl Campaign {
    pub(crate) fn versus_stages(&self, game: &Game) -> Result<BTreeSet<u32>> {
        let mut stages: BTreeSet<u32> = game.table("stock")?.values["first_stages"].clone().try_into()?;
        stages.extend(&self.past_stages);
        // Old runs keep victories by level, but only the current run has
        // individual mission loss counts.
        let played = game.missions.iter().filter(|id| {
            let progress = &self.missions[id.as_str()];
            progress.wins > 0 || progress.losses > 0
        });
        for id in played.chain(self.cleared.values().flatten()) {
            if let Some(n) = game
                .library
                .missions
                .get(id)
                .and_then(|m| game.library.stages.get(&m.battle.stage))
                .and_then(|stage| stage.number)
            {
                stages.insert(n);
            }
        }
        Ok(stages)
    }

    pub fn new(game: &Game, seed: u32) -> Result<Self> {
        let mut story = Self {
            stock: Stock::new(game)?,
            unplaced: Default::default(),
            begun: false,
            over: false,
            pending_ending: None,
            name: "Kou".into(),
            level: 0,
            clears: 0,
            companions: Default::default(),
            replay: None,
            battles: 0,
            losses: 0,
            records: Default::default(),
            score: 0,
            energy: 300,
            limit: 300,
            builds_force: false,
            learned_force: false,
            place: 10,
            home: first_place(),
            previous: 10,
            places: BTreeSet::from([10]),
            looks: Default::default(),
            time: 0,
            music: 0,
            ally: 1,
            joined: Default::default(),
            squads: Default::default(),
            missions: game
                .library
                .missions
                .keys()
                .map(|id| (id.to_string(), Progress::default()))
                .collect(),
            events: game
                .library
                .events
                .keys()
                .map(|id| (id.to_string(), Progress::default()))
                .collect(),
            cleared: Default::default(),
            past_stages: Default::default(),
            rng: seed,
        };
        story.refresh(game, false);
        Ok(story)
    }
    pub fn next_round(&self, game: &Game) -> Result<Self> {
        self.restart(game, (self.level + 1).min(7))
    }
    pub fn restart(&self, game: &Game, level: u32) -> Result<Self> {
        ensure!(self.unplaced.is_empty(), "Pending battle rewards");
        ensure!(
            level <= self.clears().min(7) && !self.replaying(),
            "Difficulty locked"
        );
        let mut story = Self::new(game, self.rng)?;
        story.name.clone_from(&self.name);
        story.stock = self.stock.clone();
        story.score = self.score;
        story.cleared = self.cleared.clone();
        story.past_stages = self.versus_stages(game)?;
        story.level = level;
        story.clears = self.clears();
        story.companions = self.companions.clone();
        if self.over {
            story.companions.extend(&self.joined);
        }
        if story.stock.owns("pl0629", -1) {
            story.energy = 500;
            story.limit = 500;
        }
        for p in story.missions.values_mut().chain(story.events.values_mut()) {
            *p = Progress::default();
        }
        story.refresh(game, false);
        Ok(story)
    }
    fn draw(&mut self, n: u32) -> u32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        ((u64::from(self.rng) * u64::from(n)) >> 32) as u32
    }
    fn meets(&self, c: &Condition) -> bool {
        let v = &c.values;
        let range = number(v, "least")..=number(v, "most");
        let count = number(v, "count") as u32;
        let mission = || &self.missions[text(v, "mission")];
        match c.test.as_str() {
            "battles" => range.contains(&i64::from(self.battles)),
            "energy" => range.contains(&i64::from(self.energy)),
            "won" => mission().wins > 0,
            "lost" => mission().wins == 0 && mission().done,
            "done" => mission().done,
            "locked" => !mission().open,
            "not_won" => mission().wins == 0,
            "event_open" => self.events[text(v, "event")].open,
            "event_locked" => !self.events[text(v, "event")].open,
            "owns" => self.stock.owns(text(v, "borg"), number(v, "colour")),
            "at" => self.place == number(v, "place") as usize,
            "day_time" => self.time == number(v, "time") as usize,
            "losses_under" => self.losses < count,
            "losses_from" => self.losses >= count,
            _ => false,
        }
    }
    fn close(&mut self, id: &str, lists: &[Vec<Condition>]) {
        if lists.is_empty() {
            return;
        }
        let p = self.missions.get_mut(id).unwrap();
        p.listed += u32::from(p.open);
        p.finished += u32::from(p.done);
        for list in lists {
            let mut done = false;
            for c in list {
                let v = &c.values;
                let ticks = number(v, "battles") as u32;
                let p = self.missions.get_mut(id).unwrap();
                match c.test.as_str() {
                    "battles" => done |= self.battles == number(v, "least") as u32,
                    "won" => {
                        let other = &self.missions[text(v, "mission")];
                        done |= other.done && other.wins > 0;
                    }
                    "delay" => {
                        if done || p.closing > 0 {
                            p.closing += 1;
                            done = p.closing > ticks;
                        }
                    }
                    "listed" => done |= p.listed >= ticks,
                    "lost_times" => done |= p.losses >= number(v, "count") as u32,
                    "forgotten" => {
                        if p.done && p.finished > ticks {
                            p.finished = 0;
                            p.done = false;
                        }
                    }
                    _ => done |= self.meets(c),
                }
            }
            if done {
                self.missions.get_mut(id).unwrap().done = true;
                break;
            }
        }
    }
    fn unlock(&mut self, mut p: Progress, lists: &[Vec<Condition>], advance: bool) -> Progress {
        if p.delay > 0 {
            if advance {
                p.delay -= 1;
                p.open = p.delay == 0;
            }
            return p;
        }
        if p.open {
            return p;
        }
        for list in lists {
            let mut met = !list.is_empty();
            for c in list {
                let v = &c.values;
                match c.test.as_str() {
                    "again" => {
                        if !p.done {
                            p.tries += 1;
                            let draw = self.draw(16);
                            let lucky = p.tries % (number(v, "every").max(1) as u32) == 0
                                && draw < number(v, "chance").max(1) as u32;
                            if lucky {
                                p.tries = 0;
                            }
                            met &= lucky;
                        }
                    }
                    "delay" => {
                        if met {
                            p.delay = number(v, "battles") as u32;
                        }
                        met = false;
                    }
                    _ => met &= self.meets(c),
                }
            }
            if met {
                p.open = true;
                break;
            }
        }
        p
    }
    fn refresh(&mut self, game: &Game, battle: bool) {
        // Order matters: a mission may see an event from the last refresh,
        // and a later event may test one opened earlier this pass.
        for (id, m) in &game.library.missions {
            self.close(id.as_str(), &m.unlist);
        }
        for (id, m) in &game.library.missions {
            if m.unlock.is_empty() || number(&m.values, "difficulties") & (1 << self.level) == 0 {
                continue;
            }
            let p = self.unlock(self.missions[id.as_str()].clone(), &m.unlock, true);
            *self.missions.get_mut(id.as_str()).unwrap() = p;
        }
        for (id, e) in &game.library.events {
            let p = self.unlock(self.events[id.as_str()].clone(), &e.unlock, battle);
            *self.events.get_mut(id.as_str()).unwrap() = p;
        }
    }
    pub fn available(&self, id: &Id) -> bool {
        if self.replaying() {
            return self.cleared.get(&self.level).is_some_and(|ids| ids.contains(id));
        }
        let p = &self.missions[id.as_str()];
        p.open && !p.done
    }
    pub fn waiting(&self, game: &Game) -> Option<(Id, usize)> {
        if self.replaying() {
            return None;
        }
        game.library.events.iter().rev().find_map(|(id, e)| {
            let p = &self.events[id.as_str()];
            let place = e.values.get("place")?.as_integer()?;
            (p.open && !p.done).then(|| (id.clone(), place as usize))
        })
    }
    pub fn immediate(&self, game: &Game) -> Option<Id> {
        if self.replaying() {
            return None;
        }
        game.library.events.iter().find_map(|(id, e)| {
            let p = &self.events[id.as_str()];
            (p.open && !p.done && !e.values.contains_key("place")).then(|| id.clone())
        })
    }
    pub fn event(&mut self, game: &Game, id: &Id) -> Result<Gifts> {
        let gifts = self.steps(game, &game.library.events[id].steps)?;
        self.events.get_mut(id.as_str()).unwrap().done = true;
        self.refresh(game, false);
        Ok(gifts)
    }
    pub fn steps(&mut self, game: &Game, steps: &[StoryStep]) -> Result<Gifts> {
        let mut gifts = Gifts::new();
        for (index, step) in steps.iter().enumerate() {
            let v = &step.values;
            let place = number(v, "place") as usize;
            let energy = number(v, "energy") as u32;
            match step.act.as_str() {
                "say" if v.contains_key("builds_force") => self.builds_force = true,
                "map_music" => self.music = number(v, "music") as u32,
                "open_place" => {
                    self.places.insert(place);
                }
                "dress_place" | "shrink_place" | "undress_place" => {
                    self.looks.insert(
                        place,
                        if step.act == "shrink_place" {
                            6
                        } else {
                            number(v, "look") as usize
                        },
                    );
                }
                "change_squad" => {
                    self.squads
                        .insert(text(v, "commander").into(), number(v, "squad") as usize);
                }
                "join" => {
                    self.joined
                        .insert(text(v, "commander").trim_start_matches("commander_").parse()?);
                }
                "limit_energy" => self.limit = energy,
                "raise_energy" if self.energy < self.limit => self.energy = self.energy.max(energy),
                "add_energy" => self.energy = (self.energy + energy).min(self.limit),
                "close_event" => self.events.get_mut(text(v, "event")).context("Story event")?.done = true,
                "give_borg" | "give_part" => {
                    gifts.insert(index, self.gift(game, step)?);
                }
                "power_up" => {
                    gifts.insert(index, self.stock.power_up(game)?);
                }
                "ending" => self.over = true,
                _ => {}
            }
        }
        for rewards in gifts.values() {
            self.records.gain(rewards);
        }
        Ok(gifts)
    }
    pub fn finish(
        &mut self,
        game: &Game,
        id: &Id,
        won: bool,
        fought: &[usize],
        defeated: &[(Id, String)],
    ) -> Result<Awards> {
        ensure!(self.available(id), "Mission already resolved");
        if self.replaying() {
            for &i in fought {
                self.stock.units[i].teach(game, if won { 2 } else { 1 })?;
            }
            let drops = if won {
                self.rewards(game, id, defeated)?
            } else {
                vec![]
            };
            self.time = (self.time + 1) % 3;
            return Ok(Awards {
                drops,
                gifts: Default::default(),
            });
        }
        self.battles += 1;
        let progress = self.missions.get_mut(id.as_str()).unwrap();
        let m = &game.library.missions[id];
        let steps = if won {
            self.score += 10;
            progress.wins += 1;
            progress.done = true;
            self.cleared.entry(self.level).or_default().insert(id.clone());
            &m.after_win
        } else {
            self.score += 1;
            progress.losses += 1;
            self.losses += 1;
            &m.after_loss
        };
        self.refresh(game, true);
        for &i in fought {
            self.stock.units[i].teach(game, if won { 2 } else { 1 })?;
        }
        let drops = if won {
            self.rewards(game, id, defeated)?
        } else {
            vec![]
        };
        self.records.gain(&drops);
        let gifts = self.steps(game, steps)?;
        if self.over {
            self.pending_ending = Some(id.clone());
        }
        self.time = (self.time + 1) % 3;
        Ok(Awards { drops, gifts })
    }
    pub fn travel(&mut self, game: &Game, direction: usize) -> Result<bool> {
        let route = |field| -> Result<usize> {
            Ok(game
                .field("map_ways", self.place, field)?
                .as_array()
                .and_then(|a| a.get(direction))
                .and_then(|v| v.as_integer())
                .context("Map direction")? as usize)
        };
        let options = [route("ways")?, route("detours")?];
        let next = options.into_iter().find(|&p| p == self.previous).or_else(|| {
            options
                .into_iter()
                .find(|&p| p != self.place && self.places.contains(&p))
        });
        if let Some(p) = next {
            self.previous = self.place;
            self.place = p;
            Ok(self.previous != self.place)
        } else {
            Ok(false)
        }
    }
    pub fn partners(&self, m: &MissionDefinition) -> Vec<usize> {
        if number(&m.values, "sides") != 3 {
            return vec![number(&m.values, "ally") as usize];
        }
        let mut choices: Vec<_> = if self.replaying() {
            (1..=13)
                .filter(|&n| {
                    matches!(n, 1 | 2 | 4..=12)
                        || self.companions.contains(&n)
                        || self.over && self.joined.contains(&n)
                })
                .collect()
        } else {
            self.joined.iter().copied().collect()
        };
        if self.clears() > 0 || self.replaying() {
            choices.push(0)
        }
        if let Some(opponents) = m.values.get("opponents").and_then(|v| v.as_array()) {
            choices.retain(|&p| p == 0 || !opponents.iter().any(|v| v.as_integer() == Some(p as i64)));
        }
        if choices.is_empty() {
            choices.push(1);
        }
        choices
    }
    pub fn budget(&self, m: &MissionDefinition) -> u32 {
        u32::try_from(number(&m.values, "budget")).unwrap_or(self.energy)
    }
    pub fn partner_squad(&self, game: &Game, m: &MissionDefinition, ally: usize) -> Result<Vec<Id>> {
        if ally == 0 {
            return Ok(Vec::new());
        }
        if let Some(value) = m.values.get("ally_squad") {
            return Ok(value.clone().try_into()?);
        }
        let name: Id = format!("commander_{ally:02}").parse()?;
        let squads = &game.library.commanders.get(&name).context("Partner")?.squads;
        let moment = if self.replaying() {
            squads.len().saturating_sub(1)
        } else {
            self.squads.get(name.as_str()).copied().unwrap_or(0)
        };
        Ok(squads
            .get(moment)
            .or_else(|| squads.last())
            .context("Partner squad")?
            .clone())
    }
    pub fn squad(&self, m: &MissionDefinition) -> Vec<usize> {
        if !self.builds_force {
            for leader in ["pl0629", "pl0615"] {
                if let Some(i) = self.stock.units.iter().position(|u| u.borg.as_str() == leader) {
                    return vec![i];
                }
            }
            return vec![];
        }
        self.stock.paid(self.budget(m)).to_vec()
    }
    pub fn plan(&self, game: &Game, id: &Id) -> Result<BattlePlan> {
        ensure!(self.available(id), "Mission locked");
        let m = &game.library.missions[id];
        let mut plan = m.battle.clone();
        plan.mission = Some(id.clone());
        let stage = &game.library.stages[&plan.stage];
        if let Some(stage) = stage.by_time.get(self.time) {
            plan.stage = stage.clone();
        }
        let list = number(&m.values, "obstacles") as usize;
        if list < stage.obstacles.len() {
            plan.obstacles = Some(list);
        }
        let players = &mut plan.teams[0].commanders;
        let units = self.squad(m);
        ensure!(!units.is_empty(), "Choose a force within the energy limit");
        players[0].is_player = true;
        players[0].squad = units
            .iter()
            .map(|&i| self.stock.units[i].story_member())
            .collect();
        let options = self.partners(m);
        let ally = if options.contains(&self.ally) {
            self.ally
        } else {
            options[0]
        };
        if ally == 0 {
            players.truncate(1);
        } else {
            let name: Id = format!("commander_{ally:02}").parse()?;
            let squad = self.partner_squad(game, m, ally)?;
            let partner = players.get_mut(1).context("Partner spawn")?;
            partner.commander = Some(name);
            partner.skill = (number(&m.values, "ally_skill") as u32 + self.level).min(15);
            partner.squad = squad
                .into_iter()
                .map(|borg| SquadMember {
                    borg,
                    colour: None,
                    level: None,
                    health: None,
                })
                .collect();
        }
        if self.level > 0 {
            let enemy = &mut plan.teams[1];
            for commander in &mut enemy.commanders {
                commander.skill = (commander.skill + self.level).min(15);
                commander.level = (commander.level + self.level as i32).min(9);
            }
            for step in enemy.waves.iter_mut().flatten() {
                if let WaveAct::Send(unit) = &mut step.act {
                    unit.skill = (unit.skill + self.level).min(15);
                    unit.level = (unit.level + self.level as i32).min(9);
                }
            }
        }
        let screen: toml::Table = toml::from_str(include_str!(
            "../../../content/definitions/screens/campaign_versus.toml"
        ))?;
        for draw in screen["values"]["limits"]["wave_colours"]
            .as_array()
            .context("Wave colours")?
        {
            let mut row = draw.as_table().context("Colour draw")?.clone();
            if number(&row, "from_level") <= i64::from(self.level) {
                row.remove("from_level");
                plan.wave_colours
                    .push(toml::Value::Table(row).try_into::<ColourDraw>()?);
            }
        }
        Ok(plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn game() -> Result<Game> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        Game::load(
            crate::paths(disc.into(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../content")),
            std::path::Path::new(&cache),
        )
    }
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn story_opening_and_force_orders() -> Result<()> {
        let game = game()?;
        let mut story = Campaign::new(&game, 41)?;
        assert_eq!(story.stock.cost(), 300);
        assert_eq!(story.stock.units.len(), 3);
        assert_eq!(story.stock.forces.len(), 20);
        assert!(story.stock.insert(1, 0));
        assert!(!story.stock.insert(1, 1));
        assert_eq!(story.stock.paid(300), [1]);
        assert!(story.stock.reorder(1, 0));
        assert_eq!(story.stock.paid(300), [0]);
        assert!(!story.stock.transfer(false, 1));
        assert!(story.stock.remove(1));
        assert!(story.stock.transfer(false, 1));
        assert!(story.stock.transfer(true, 0));
        assert!(story.stock.insert(1, 0));
        assert!(story.stock.insert(2, 1));
        let available = |s: &Campaign| {
            game.missions
                .iter()
                .enumerate()
                .filter_map(|(i, id)| s.available(id).then_some(i + 1))
                .collect::<Vec<_>>()
        };
        assert_eq!(available(&story), [1]);
        let settle = |s: &mut Campaign| -> Result<()> {
            while let Some(id) = s.immediate(&game) {
                s.event(&game, &id)?;
            }
            Ok(())
        };
        for i in 0..3 {
            let id = &game.missions[i];
            let m = &game.library.missions[id];
            story.steps(&game, &m.before)?;
            let plan = story.plan(&game, id)?;
            let players = &plan.teams[0].commanders;
            assert_eq!(players[0].squad.len(), 1);
            assert_eq!(players[0].squad[0].borg.as_str(), "pl0615");
            if i == 2 {
                assert_eq!(players[1].commander.as_ref().unwrap().as_str(), "commander_01");
                assert!(!players[1].squad.is_empty());
            } else {
                assert_eq!(players.len(), 1);
            }
            let mut scene = game.deploy(plan, 284857219, true)?;
            scene.tick(Default::default())?;
            assert!(scene.player().is_some());
            drop(scene);
            if i == 0 {
                let mut loss = story.clone();
                loss.finish(&game, id, false, &[0], &[])?;
                settle(&mut loss)?;
                assert!(loss.available(id));
                assert_eq!(loss.stock.units[0].experience, 1);
            }
            story.finish(
                &game,
                id,
                true,
                &[0],
                &vec![("pl0000".parse()?, "normal".into()); 24],
            )?;
            settle(&mut story)?;
            if i == 0 {
                assert_eq!(story.energy, 310);
                assert!(story.places.contains(&5));
                assert!(story.available(&game.missions[1]));
                assert!(!story.travel(&game, 0)?);
                for direction in [2, 2, 0] {
                    assert!(story.travel(&game, direction)?);
                }
                assert_eq!(story.place, 5);
            }
            if i == 1 {
                assert!(story.joined.contains(&1));
                assert!(story.available(&game.missions[2]) && story.available(&game.missions[3]));
                for direction in [1, 2] {
                    assert!(story.travel(&game, direction)?);
                }
                assert_eq!(story.place, 12);
            }
        }
        assert_eq!(story.stock.units[0].experience, 6);
        assert_eq!(story.stock.units[1].experience, 0);
        assert_eq!(story.stock.units.len(), 6);
        story.builds_force = true;
        story.energy = 400;
        assert_eq!(story.squad(&game.library.missions[&game.missions[3]]), [1, 2]);
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn campaign_can_reach_ending() -> Result<()> {
        let game = game()?;
        let mut story = Campaign::new(&game, 10)?;
        for _ in 0..600 {
            if story.over {
                let last = story.pending_ending.as_ref().expect("Ending mission");
                assert!(
                    game.library.missions[last]
                        .after_win
                        .iter()
                        .any(|step| step.act == "ending")
                );
                assert!(story.records.borgs > 0);
                assert_eq!(story.next_round(&game)?.records, records::Records::default());
                return Ok(());
            }
            if let Some(id) = story.immediate(&game) {
                story.event(&game, &id)?;
                continue;
            }
            if let Some((id, p)) = story.waiting(&game)
                && story.places.contains(&p)
            {
                story.place = p;
                story.event(&game, &id)?;
                continue;
            }
            let choice = game.missions.iter().filter(|id| story.available(id)).find(|id| {
                story
                    .places
                    .contains(&(number(&game.library.missions[*id].values, "place") as usize))
            });
            let Some(id) = choice else { break };
            let m = &game.library.missions[id];
            story.place = number(&m.values, "place") as usize;
            story.steps(&game, &m.before)?;
            if number(&m.values, "sides") == 3 {
                let previous = story.ally;
                for ally in story.partners(m) {
                    story.ally = ally;
                    let preview = story.partner_squad(&game, m, ally)?;
                    let plan = story.plan(&game, id)?;
                    let deployed = plan.teams[0]
                        .commanders
                        .get(1)
                        .into_iter()
                        .flat_map(|c| &c.squad)
                        .map(|member| &member.borg);
                    assert!(deployed.eq(&preview), "Partner {ally} in {id}");
                }
                story.ally = previous;
            }
            let plan = story.plan(&game, id).with_context(|| id.to_string())?;
            ensure!(
                plan.borgs().all(|b| game.index.entries.contains_key(b)),
                "Missing fighter in {id}"
            );
            story.finish(&game, id, true, &[0], &[])?;
        }
        anyhow::bail!(
            "Stopped after {} battles at {} GF, available {:?}, waiting {:?}",
            story.battles,
            story.energy,
            game.missions
                .iter()
                .filter(|id| story.available(id))
                .collect::<Vec<_>>(),
            story.waiting(&game)
        )
    }
}
