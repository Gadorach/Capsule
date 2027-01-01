//! Replay uses the existing inventory with a temporary map and difficulty.
//! Restore the live campaign before every save, including saves in Force Edit.
use super::*;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Resume {
    level: u32,
    energy: u32,
    builds_force: bool,
    learned_force: bool,
    place: usize,
    previous: usize,
    home: usize,
    places: BTreeSet<usize>,
    looks: BTreeMap<usize, usize>,
    music: u32,
    time: usize,
    ally: usize,
}
impl Campaign {
    pub fn clears(&self) -> u32 {
        // Before difficulty selection, saves only recorded the current
        // level and whether the last battle had been won.
        let level = self.replay.as_ref().map_or(self.level, |r| r.level);
        self.clears.max(level + u32::from(self.over))
    }
    pub fn replaying(&self) -> bool {
        self.replay.is_some()
    }
    pub fn start_replay(&mut self, game: &Game, level: u32) -> Result<()> {
        ensure!(
            !self.replaying() && self.clears() >= 2 && level < self.clears() && self.pending_ending.is_none(),
            "Replay locked"
        );
        ensure!(
            self.cleared.get(&level).is_some_and(|ids| !ids.is_empty()),
            "No victories at this level"
        );
        let settings: toml::Table = toml::from_str(include_str!(
            "../../../../content/definitions/screens/campaign.toml"
        ))?;
        let values = &settings["values"];
        let count = values["map"]["places"].as_array().context("Map places")?.len();
        ensure!(count <= game.table("map_ways")?.rows.len(), "Replay routes");
        let music = values["rules"]["replay_music"]
            .as_integer()
            .context("Replay music")? as u32;
        let energy = values["strips"]["energy"]["replay"]
            .as_integer()
            .context("Replay GF")? as u32;
        self.replay = Some(Resume {
            level: self.level,
            energy: self.energy,
            builds_force: self.builds_force,
            learned_force: self.learned_force,
            place: self.place,
            previous: self.previous,
            home: self.home,
            places: std::mem::take(&mut self.places),
            looks: std::mem::take(&mut self.looks),
            music: self.music,
            time: self.time,
            ally: self.ally,
        });
        self.level = level;
        self.energy = energy;
        self.music = music;
        self.places.extend(0..count);
        self.builds_force = true;
        self.learned_force = true;
        Ok(())
    }
    pub fn end_replay(&mut self) {
        if let Some(r) = self.replay.take() {
            self.level = r.level;
            self.energy = r.energy;
            self.builds_force = r.builds_force;
            self.learned_force = r.learned_force;
            self.place = r.place;
            self.previous = r.previous;
            self.home = r.home;
            self.places = r.places;
            self.looks = r.looks;
            self.music = r.music;
            self.time = r.time;
            self.ally = r.ally;
        }
    }
}
