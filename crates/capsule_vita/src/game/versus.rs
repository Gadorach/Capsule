//! The part of a campaign used by `brought_files.rhai` and the four
//! seats of a Versus match.
use super::*;
use crate::campaign::Campaign;
use capsule_content::definition::battle::TimeOut;
use fastrand::Rng;
use serde::Serialize;

/// The desktop identifies a copy by number, even when its place changes.
/// Only the local menu uses the cached cost; peers use their own definitions.
#[derive(Serialize)]
pub(crate) struct Member {
    number: usize,
    place: usize,
    pub borg: Id,
    pub colour: String,
    pub level: usize,
    experience: u32,
    is_new: bool,
    #[serde(skip)]
    pub cost: u32,
}

impl Member {
    pub fn price(&self, side: usize) -> u32 {
        if side == 0 { self.cost } else { self.cost * 2 / 3 }
    }
    fn deploy(&self) -> SquadMember {
        SquadMember {
            borg: self.borg.clone(),
            colour: Some(self.colour.clone()),
            level: Some(self.level as i32),
            health: None,
        }
    }
}

#[derive(Serialize)]
struct SavedForce {
    name: Option<String>,
    units: Vec<usize>,
}

/// The only campaign fields a Versus room needs. Keep this separate from
/// the on-card save, including when the player only uses it locally.
#[derive(Serialize)]
pub(crate) struct VersusFile {
    name: String,
    owned: Vec<Member>,
    stored: Vec<Member>,
    forces: Vec<SavedForce>,
    force: usize,
    next_number: usize,
    stages: BTreeSet<u32>,
    known: BTreeMap<&'static str, BTreeMap<String, Vec<String>>>,
}

impl Campaign {
    pub(crate) fn versus_file(&self, game: &Game) -> Result<VersusFile> {
        let stock = &self.stock;
        let members = |ids: &[usize]| {
            ids.iter()
                .enumerate()
                .map(|(place, &id)| {
                    let unit = &stock.units[id];
                    Member {
                        number: id + 1,
                        place,
                        borg: unit.borg.clone(),
                        colour: unit.colour.clone(),
                        level: unit.level,
                        experience: unit.experience,
                        is_new: stock.is_new(crate::campaign::Pick::Borg(id)),
                        cost: unit.cost,
                    }
                })
                .collect()
        };
        let forces = stock
            .forces
            .iter()
            .map(|force| SavedForce {
                name: (!force.name.is_empty()).then(|| force.name.clone()),
                units: force.slots.iter().map(|&id| id + 1).collect(),
            })
            .collect();
        Ok(VersusFile {
            name: self.name.clone(),
            owned: members(&stock.box_ids),
            stored: members(&stock.stored),
            forces,
            force: stock.active,
            next_number: stock.units.len() + 1,
            stages: self.versus_stages(game)?,
            known: BTreeMap::from([("owned", BTreeMap::new()), ("seen", BTreeMap::new())]),
        })
    }
}

pub(crate) struct Lineup {
    pub number: usize,
    pub name: String,
    // Positions in the box, resolved once from the stable copy numbers.
    pub units: Vec<usize>,
}

pub(crate) struct Stage {
    pub number: usize,
    pub id: Id,
}

pub(crate) const TIMES: [u32; 4] = [0, 300, 600, 900];

/// Places 0 and 2 are green; 1 and 3 are red. Force indices refer to
/// the current file's compacted list. None draws a squad from the box.
#[derive(Clone, Copy)]
pub(crate) struct Seats {
    pub player: usize,
    // Position of each controller, including the ones assigned to the CPU.
    // Swapping places must preserve commander identity and draw order.
    pub places: [usize; 4],
    pub closed: [bool; 4],
    pub forces: [Option<usize>; 4],
}

impl Default for Seats {
    fn default() -> Self {
        Self {
            player: 0,
            places: [0, 1, 2, 3],
            closed: [false; 4],
            forces: [None; 4],
        }
    }
}

impl Seats {
    pub fn move_to(&mut self, to: usize) -> bool {
        if self.closed[to] && self.closed[self.player ^ 2] && to != self.player ^ 2 {
            return false;
        }
        self.closed.swap(to, self.player);
        self.forces.swap(to, self.player);
        let other = self.places.iter().position(|&seat| seat == to).unwrap();
        self.places.swap(0, other);
        self.player = to;
        true
    }
    pub fn toggle(&mut self, seat: usize) -> bool {
        if seat == self.player || self.closed[seat ^ 2] {
            return false;
        }
        self.closed[seat] = !self.closed[seat];
        true
    }
}

pub(crate) struct Setup {
    pub owned: Vec<Member>,
    pub forces: Vec<Lineup>,
    pub stages: Vec<Stage>,
    pub random_stage: usize,
    pub selected: [Option<usize>; 2],
    pub energy: [u32; 2],
    pub limits: [u32; 2],
    pub stage: Option<usize>,
    pub time: usize,
    pub skill: u32,
}

impl Setup {
    pub fn new(game: &Game, file: VersusFile) -> Result<Self> {
        let positions: BTreeMap<_, _> = file.owned.iter().map(|u| (u.number, u.place)).collect();
        let mut forces = Vec::new();
        let mut least = u32::MAX;
        let mut most = 0;
        for (i, force) in file.forces.into_iter().enumerate() {
            if force.units.is_empty() {
                continue;
            }
            let units = force
                .units
                .iter()
                .map(|n| positions.get(n).copied().context("Force member outside the box"))
                .collect::<Result<Vec<_>>>()?;
            least = least.min(file.owned[units[0]].cost);
            most = most.max(units.iter().map(|&slot| file.owned[slot].cost).sum::<u32>());
            forces.push(Lineup {
                number: i + 1,
                name: force.name.unwrap_or_default(),
                units,
            });
        }
        ensure!(!forces.is_empty(), "Create a force in Force Edit first.");
        let selected = forces
            .iter()
            .position(|force| force.number == file.force + 1)
            .unwrap_or(0);
        let order = &game.table("versus_stages")?.rows;
        let mut stages = Vec::new();
        // The last entry is the random-stage choice.
        let (random, named) = order.split_last().context("Versus stages")?;
        let number_of = |row: &toml::Table| -> Result<u32> {
            Ok(u32::try_from(
                row.get("stage")
                    .and_then(toml::Value::as_integer)
                    .context("Versus stage")?,
            )?)
        };
        let random_stage = number_of(random)? as usize;
        for row in named {
            let n = number_of(row)?;
            if !file.stages.contains(&n) {
                continue;
            }
            let (id, stage) = game
                .library
                .stages
                .iter()
                .find(|(_, s)| s.number == Some(n))
                .context("Missing Versus stage")?;
            let number = n as usize;
            let time = game
                .field("versus_times", number, "time")?
                .as_integer()
                .context("Stage time")?;
            let id = stage.by_time.get(usize::try_from(time)?).unwrap_or(id).clone();
            stages.push(Stage { number, id });
        }
        ensure!(!stages.is_empty(), "No unlocked Versus stages");
        Ok(Self {
            owned: file.owned,
            forces,
            stages,
            random_stage,
            selected: [Some(selected), None],
            energy: [2000u32.clamp(least, most); 2],
            limits: [least, most],
            stage: None,
            time: 0,
            skill: 4,
        })
    }

    pub fn force(&self, side: usize) -> Option<&Lineup> {
        self.selected[side].map(|n| &self.forces[n])
    }

    pub fn paid(&self, side: usize) -> &[usize] {
        self.funded(self.selected[side], self.energy[side], side)
    }

    pub fn funded(&self, selected: Option<usize>, mut left: u32, side: usize) -> &[usize] {
        let Some(force) = selected.and_then(|i| self.forces.get(i)) else {
            return &[];
        };
        let count = force
            .units
            .iter()
            .take_while(|&&id| {
                let Some(rest) = left.checked_sub(self.owned[id].price(side)) else {
                    return false;
                };
                left = rest;
                true
            })
            .count();
        &force.units[..count]
    }

    pub fn ready(&self, side: usize) -> bool {
        if self.force(side).is_some() {
            !self.paid(side).is_empty()
        } else {
            self.owned
                .iter()
                .any(|unit| unit.price(side) <= self.energy[side])
        }
    }

    pub(crate) fn squad(&self, side: usize, rng: &mut Rng) -> Vec<SquadMember> {
        self.draw(self.selected[side], self.energy[side], side, rng)
    }

    fn draw(&self, selected: Option<usize>, energy: u32, side: usize, rng: &mut Rng) -> Vec<SquadMember> {
        if selected.is_some() {
            return self
                .funded(selected, energy, side)
                .iter()
                .map(|&id| self.owned[id].deploy())
                .collect();
        }
        // drawn_squad chooses a file on each draw (even with only one
        // file), then an affordable copy. Removal preserves the box order.
        let mut pool: Vec<_> = self.owned.iter().collect();
        let mut left = energy;
        let mut squad = Vec::new();
        while squad.len() < 30 {
            let _file = rng.i64(0..1);
            pool.retain(|unit| unit.price(side) <= left);
            if pool.is_empty() {
                break;
            }
            let unit = pool.remove(rng.i64(0..pool.len() as i64) as usize);
            left -= unit.price(side);
            squad.push(unit.deploy());
        }
        squad
    }

    pub fn plan(&self, game: &Game, seed: u64) -> Result<BattlePlan> {
        ensure!(self.ready(0) && self.ready(1), "First borg exceeds the GF limit");
        self.seated_plan(
            game,
            seed,
            Seats {
                closed: [false, false, true, true],
                forces: [self.selected[0], self.selected[1], None, None],
                ..Default::default()
            },
        )
    }

    pub fn seated_plan(&self, game: &Game, seed: u64, seats: Seats) -> Result<BattlePlan> {
        ensure!(
            seats.player < 4 && !seats.closed[seats.player],
            "Missing local player"
        );
        let mut rng = Rng::with_seed(seed);
        // The sole player's stage vote wins. Random is a second draw.
        let _vote = rng.i64(0..1);
        let stage = &self.stages[self
            .stage
            .unwrap_or_else(|| rng.i64(0..self.stages.len() as i64) as usize)];
        let mut plan = game.plan(game.defaults());
        plan.stage = stage.id.clone();
        plan.obstacles = Some(3);
        let seconds = TIMES[self.time];
        plan.ending.time = (seconds != 0).then_some(seconds * 60);
        plan.ending.time_out = Some(TimeOut::Draw);
        let mut starts = [rng.i64(0..4), rng.i64(0..4)];
        let human = plan.teams[0].commanders[0].clone();
        let computer = plan.teams[1].commanders[0].clone();
        for (side, team) in plan.teams.iter_mut().enumerate() {
            team.only_players_cost = side == 0;
            team.outlives_squads = side == 0;
            team.commanders.clear();
        }
        // The local camera and results identify the player's team as zero.
        // Keep the chosen side's starting points and GF when normalising it.
        for (port, seat) in seats.places.into_iter().enumerate() {
            if seats.closed[seat] {
                continue;
            }
            let side = seat % 2;
            let row = (stage.number * 2 + side) * 4 + starts[side] as usize % 4;
            starts[side] += 1;
            let [x, z]: [f32; 2] = game.field("versus_starts", row, "place")?.clone().try_into()?;
            let player = port == 0;
            let mut commander = if player { human.clone() } else { computer.clone() };
            commander.start.place = Place::At([x, 0., z]);
            commander.start.keeps_to_stage = true;
            commander.squad = self.draw(
                seats.forces[seat],
                self.energy[side],
                usize::from(!player),
                &mut rng,
            );
            ensure!(!commander.squad.is_empty(), "First borg exceeds the GF limit");
            if player {
                commander.port = Some(0);
                commander.view = Some(0);
                commander.skill = 0;
            } else {
                commander.commander = Some(format!("commander_{port:02}").parse()?);
                commander.skill = self.skill;
            }
            plan.teams[side ^ (seats.player % 2)].commanders.push(commander);
        }
        ensure!(!plan.teams[1].commanders.is_empty(), "No opponent");
        let rows = &game.table("battle_musics")?.rows;
        ensure!(!rows.is_empty(), "Missing battle music");
        plan.music = Some(game.music_at("battle_musics", rng.i64(0..rows.len() as i64) as usize)?);
        Ok(plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use capsule_simulation::battle::BattleOutcome;

    #[test]
    fn seats_keep_a_player_on_each_team() {
        let mut s = Seats::default();
        assert!(!s.toggle(0));
        assert!(s.toggle(2));
        assert!(s.toggle(1));
        assert!(!s.toggle(3));
        assert!(!s.move_to(1));
        assert!(s.move_to(2));
        assert!(s.move_to(3));
        assert_eq!(s.closed, [true, true, false, false]);
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn unlocked_stages_deploy_and_the_timer_can_end_in_a_draw() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let mut story = Campaign::new(&game, 42)?;
        let initial = Setup::new(&game, story.versus_file(&game)?)?;
        assert_eq!(initial.selected, [Some(0), None]);
        assert_eq!(initial.limits, [story.stock.cost(); 2]);
        assert_eq!(initial.energy, initial.limits);
        let mut file = story.versus_file(&game)?;
        file.stages
            .extend(game.library.stages.values().filter_map(|s| s.number));
        let mut setup = Setup::new(&game, file)?;
        assert!(setup.stages.len() > initial.stages.len());
        assert_eq!(setup.stages.len() + 1, game.table("versus_stages")?.rows.len());
        setup.time = 3;
        for i in 0..setup.stages.len() {
            setup.stage = Some(i);
            let mut plan = setup.plan(&game, i as u64)?;
            assert_eq!(plan.ending.time, Some(54_000));
            assert_eq!(plan.ending.time_out, Some(TimeOut::Draw));
            assert_eq!(plan.stage, setup.stages[i].id);
            assert!(
                plan.teams
                    .iter()
                    .all(|side| side.commanders[0].start.keeps_to_stage)
            );
            plan.ending.time = Some(1);
            let mut scene = game.deploy(plan, i as u64, true)?;
            for _ in 0..300 {
                scene.tick(UnitCommand::default())?;
                if scene.battle.outcome().is_some() {
                    break;
                }
            }
            assert_eq!(scene.battle.outcome(), Some(BattleOutcome::Draw), "stage {i}");
        }
        eprintln!("{} Versus stages deployed and timed out", setup.stages.len());
        story.stock.disband();
        assert!(Setup::new(&game, story.versus_file(&game)?).is_err());
        Ok(())
    }
}
