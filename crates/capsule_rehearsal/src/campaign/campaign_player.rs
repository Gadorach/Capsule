use std::collections::BTreeMap;

use capsule_screen::input::ScreenButton;
use fastrand::Rng;
use rhai::{Array, Dynamic, INT, Map};
use tracing::info;

use super::force_building::with_best_force;
use super::map_road::MapRoad;
use super::partner_choice::PartnerChoice;
use super::{BattleRecord, CampaignPlan, CampaignRecord, LossPlan, RehearsalError};
use crate::game::memory::{list, number, part, word};
use crate::game::{BattleGlance, RehearsedGame, SeenBorg};

/// Ticks after which a screen that shows nothing else waits for ever.
const PATIENCE: u32 = 30_000;
/// Battles after which a campaign has no end.
const MOST_BATTLES: INT = 2_000;
/// Defeats of each borg of the other side in a battle that is cut short.
const DEFEATS: INT = 3;
/// Ticks of a battle that is cut short as soon as it can be.
const SHORTEST_BATTLE: u32 = 900;
/// Ticks between two presses of a button, which is let go in between.
const PRESS_TICKS: u64 = 2;
/// Ticks without any blow after which a battle may go nowhere.
const QUIET_TICKS: u32 = 3_000;
/// Presses between two of the button that skips or that ends a name.
const SKIP_PRESSES: u64 = 16;

const CAMPAIGN: &str = "campaign";
const BATTLE: &str = "campaign_battle";
const ENDING: &str = "ending";
const RECORDS: &str = "campaign_records";
const GARAGE: &str = "garage";
/// Screens that only one button ends before their time.
const FILMS: [&str; 3] = ["opening_film", "prologue", ENDING];
/// Names of the states of the campaign that are not answered.
const SILENT_STATES: [&str; 3] = ["rewarding", "leaving", "leaving_map"];

/// A mission the player goes to.
#[derive(Debug, Clone, Default)]
struct ChosenMission {
    id: String,
    ally: INT,
    /// Which of its squads the ally has.
    ally_squad: INT,
    /// Numbers of the borgs that fight.
    fought: Array,
}

/// A player who goes through the campaign from the title, again and again.
#[derive(Debug)]
pub struct CampaignPlayer<Game> {
    game: Game,
    plan: CampaignPlan,
    record: CampaignRecord,
    luck: Rng,
    ticks: u64,
    /// What was on the screen at the last tick, and for how many ticks.
    place: String,
    still: u32,
    /// The screen of the last tick.
    screen: String,
    battle_ticks: u32,
    /// Hit points of the borgs of the battle at the last tick, and ticks since they have gone down.
    health: f32,
    quiet_ticks: u32,
    /// Whether the player has won the battle that is on the screen, once it has ended by itself.
    outcome: Option<bool>,
    mission: ChosenMission,
    partners: PartnerChoice,
    /// Defeats of each mission in this campaign.
    losses: BTreeMap<String, u32>,
}

impl<Game: RehearsedGame> CampaignPlayer<Game> {
    /// A player in front of the title.
    pub fn new(game: Game, plan: CampaignPlan) -> Self {
        Self {
            game,
            plan,
            record: CampaignRecord::default(),
            luck: Rng::with_seed(plan.seed),
            ticks: 0,
            place: String::new(),
            still: 0,
            screen: String::new(),
            battle_ticks: 0,
            health: 0.0,
            quiet_ticks: 0,
            outcome: None,
            mission: ChosenMission::default(),
            partners: PartnerChoice::default(),
            losses: BTreeMap::new(),
        }
    }

    /// What has happened until now.
    pub const fn record(&self) -> &CampaignRecord {
        &self.record
    }

    /// Plays until the records of the last campaign are left.
    ///
    /// # Errors
    /// Fails when the game does, or when the campaign cannot be finished.
    pub fn play(&mut self) -> Result<(), RehearsalError> {
        while self.record.endings < self.plan.campaigns {
            self.look()?;
            self.step()?;
        }
        Ok(())
    }

    /// Plays until some more battles are over and the player can go where he wants again, or reads the last records.
    ///
    /// # Errors
    /// Fails when the game does, or when nothing goes on any more.
    pub fn play_battles(&mut self, count: u32) -> Result<(), RehearsalError> {
        let last = self.record.battle_count() + count;
        loop {
            self.look()?;
            if self.record.battle_count() >= last && self.is_at_rest() {
                return Ok(());
            }
            self.step()?;
        }
    }

    fn is_at_rest(&self) -> bool {
        match self.screen.as_str() {
            CAMPAIGN => can_leave(self.game.memory()),
            screen => screen == RECORDS,
        }
    }

    /// Notices what is on the screen.
    fn look(&mut self) -> Result<(), RehearsalError> {
        let screen = self.game.screen();
        if screen != self.screen {
            if self.screen == RECORDS {
                self.record.endings += 1;
                self.losses.clear();
            }
            self.record.screens.insert(screen.clone());
            if let Some(is_won) = self.outcome.take() {
                let battle = BattleRecord {
                    is_won,
                    is_cut: false,
                    ticks: self.battle_ticks,
                    quiet_ticks: self.quiet_ticks,
                };
                info!(mission = self.mission.id, ?battle, "battle over");
                self.finish(battle);
            }
            self.battle_ticks = 0;
            self.quiet_ticks = 0;
        }
        let place = self.describe(&screen);
        self.screen = screen;
        if place == self.place {
            self.still += 1;
        } else {
            self.still = 0;
            info!(ticks = self.ticks, "{place}");
            self.place = place;
        }
        if self.still > PATIENCE {
            return Err(RehearsalError::Stuck {
                place: self.place.clone(),
            });
        }
        Ok(())
    }

    /// The screen and what happens there.
    fn describe(&self, screen: &str) -> String {
        let memory = self.game.memory();
        let happening = match screen {
            CAMPAIGN => format!(
                "{} {} {} step {}",
                word(memory, &["state"]),
                word(memory, &["mission"]),
                word(memory, &["event"]),
                number(memory, &["step"])
            ),
            BATTLE if is_taught(memory) => word(memory, &["lesson", "state"]),
            BATTLE => word(memory, &["lead", "state"]),
            _ => word(memory, &["state"]),
        };
        format!("{screen} {} {happening}", self.mission.id)
    }

    fn step(&mut self) -> Result<(), RehearsalError> {
        let is_pressed = self.ticks.is_multiple_of(PRESS_TICKS);
        self.ticks += 1;
        self.record.ticks = self.ticks;
        let button = match self.screen.as_str() {
            CAMPAIGN => self.travel()?,
            BATTLE => {
                if self.fight()? {
                    return Ok(());
                }
                let waits = self.outcome.is_some() || is_taught(self.game.memory());
                waits.then_some(ScreenButton::Confirm)
            }
            screen if FILMS.contains(&screen) => Some(ScreenButton::Start),
            // The player looks at the garage without touching anything.
            GARAGE if word(self.game.memory(), &["state"]) == "free" => Some(ScreenButton::Start),
            _ => Some(self.answer()),
        };
        let button = button.filter(|_| is_pressed);
        let result = self.game.advance(button.as_slice());
        result.map_err(|source| self.failure(source))
    }

    fn failure(&self, source: Box<dyn std::error::Error + Send + Sync>) -> RehearsalError {
        RehearsalError::Game {
            place: self.place.clone(),
            source,
        }
    }

    /// Accepts, and skips now and then.
    fn answer(&self) -> ScreenButton {
        if (self.ticks / PRESS_TICKS).is_multiple_of(SKIP_PRESSES) {
            ScreenButton::Start
        } else {
            ScreenButton::Confirm
        }
    }

    /// What to press on the map.
    fn travel(&mut self) -> Result<Option<ScreenButton>, RehearsalError> {
        let memory = self.game.memory();
        let state = word(memory, &["state"]);
        match state.as_str() {
            "map" => {
                if !can_leave(memory) {
                    return Ok(None);
                }
                if is_called_to_garage(memory) {
                    return Ok(Some(ScreenButton::Extra));
                }
                if let Some(campaign) = self.stronger(memory) {
                    let saves = self.game.saves();
                    saves.chosen().set(saves.used_part(CAMPAIGN), campaign);
                    let result = self
                        .game
                        .open(CAMPAIGN, Map::from([("mode".into(), "continue".into())]));
                    result.map_err(|source| self.failure(source))?;
                    return Ok(None);
                }
                let target = self.choose_place(memory)?;
                let step = MapRoad::read(memory).first_step(target)?;
                Ok(Some(step.unwrap_or(ScreenButton::Confirm)))
            }
            "list" => {
                let missions = list(memory, &["list", "missions"]);
                let chosen = number(memory, &["list", "first"]) + number(memory, &["list", "cursor"]);
                let wanted = self.wanted_mission(&missions).unwrap_or_default();
                Ok(Some(if usize::try_from(chosen) == Ok(wanted) {
                    ScreenButton::Confirm
                } else {
                    ScreenButton::Down
                }))
            }
            "partners" => {
                let shown = number(memory, &["campaign", "ally"]);
                Ok(Some(self.partners.answer(shown)))
            }
            state if SILENT_STATES.contains(&state) => {
                if state == "leaving" {
                    let mission = chosen_mission(memory);
                    self.leave(mission);
                } else if self.still == 0 {
                    for reward in list(memory, &["gains", "rewards"]) {
                        let kind = word(&reward, &["kind"]);
                        *self.record.rewards.entry(kind).or_default() += 1;
                    }
                }
                Ok(None)
            }
            state => {
                if state == "event" {
                    let event = word(memory, &["event"]);
                    self.record.events.insert(event);
                }
                Ok(Some(self.answer()))
            }
        }
    }

    /// Goes to a battle, which every tick of the fade tells again.
    fn leave(&mut self, mission: ChosenMission) {
        if self.partners.leave(mission.ally) {
            info!(
                mission = mission.id,
                partner = mission.ally,
                squad = mission.ally_squad,
                "partner chosen"
            );
            *self.record.partners.entry(mission.ally).or_default() += 1;
        }
        self.mission = mission;
    }

    /// The campaign with a better force, when the player can build one.
    fn stronger(&self, memory: &Dynamic) -> Option<Dynamic> {
        let campaign = part(memory, &["campaign"]);
        let can_build = part(&campaign, &["builds_force"]).as_bool().unwrap_or_default()
            && part(&campaign, &["replay"]).is_unit();
        can_build
            .then(|| with_best_force(&campaign, self.game.library()))
            .flatten()
    }

    /// The place to go to: a scene first, then the mission that has been played the least.
    fn choose_place(&self, memory: &Dynamic) -> Result<INT, RehearsalError> {
        let battles = number(memory, &["campaign", "battles"]);
        if battles > MOST_BATTLES {
            return Err(RehearsalError::Endless {
                place: self.place.clone(),
            });
        }
        let board = list(memory, &["board"]);
        let places = board.iter().enumerate().filter_map(|(place, waiting)| {
            let missions = list(waiting, &["missions"]);
            let times = match self.wanted_mission(&missions) {
                Some(wanted) => 1 + self.record.battles(&missions[wanted].to_string()),
                // Only a scene waits there.
                None if number(waiting, &["marks"]) != 0 => 0,
                None => return None,
            };
            Some((times, place))
        });
        let best = places.min().and_then(|(_, place)| INT::try_from(place).ok());
        best.ok_or(RehearsalError::NothingWaits { battles })
    }

    /// Position of the mission of a list that has been played the least.
    fn wanted_mission(&self, missions: &[Dynamic]) -> Option<usize> {
        (0..missions.len()).min_by_key(|position| self.record.battles(&missions[*position].to_string()))
    }

    /// Notices the end of a battle, or cuts it short once it has lasted long enough, which it tells.
    fn fight(&mut self) -> Result<bool, RehearsalError> {
        let Some(battle) = self.game.battle() else {
            return Ok(false);
        };
        self.battle_ticks += 1;
        self.quiet_ticks = if battle.health < self.health {
            0
        } else {
            self.quiet_ticks + 1
        };
        self.health = battle.health;
        if self.quiet_ticks == QUIET_TICKS && battle.is_running {
            info!(
                mission = self.mission.id,
                ticks = self.battle_ticks,
                units = self.game.told_battle(),
                "nobody is hurt"
            );
        }
        self.outcome = battle.outcome;
        if battle.is_running {
            // The plan tells how long a battle can last.
            self.still = 0;
        }
        let longest = if self.defeats() < self.plan.patience {
            self.plan.battle_ticks
        } else {
            self.plan.battle_ticks.min(SHORTEST_BATTLE)
        };
        if self.outcome.is_some() || !battle.is_running || self.battle_ticks < longest {
            return Ok(false);
        }
        let is_won = !self.loses();
        let arguments = self.result(&battle, is_won);
        let battle = BattleRecord {
            is_won,
            is_cut: true,
            ticks: self.battle_ticks,
            quiet_ticks: self.quiet_ticks,
        };
        info!(
            mission = self.mission.id,
            ?battle,
            units = self.game.told_battle(),
            "battle cut short"
        );
        self.finish(battle);
        let result = self.game.open(CAMPAIGN, arguments);
        result.map_err(|source| self.failure(source))?;
        Ok(true)
    }

    /// Defeats of the mission in this campaign.
    fn defeats(&self) -> u32 {
        self.losses.get(&self.mission.id).copied().unwrap_or_default()
    }

    fn loses(&mut self) -> bool {
        match self.plan.losses {
            LossPlan::First(count) => self.defeats() < count,
            LossPlan::Share(share) => self.luck.f32() < share,
        }
    }

    /// What the campaign is told of a battle that is cut short.
    fn result(&self, battle: &BattleGlance, is_won: bool) -> Map {
        let borgs: Array = battle.opponents.iter().map(defeated).collect();
        Map::from([
            ("mode".into(), "after".into()),
            ("mission".into(), self.mission.id.clone().into()),
            ("is_won".into(), is_won.into()),
            ("ally".into(), self.mission.ally.into()),
            ("fought".into(), self.mission.fought.clone().into()),
            (
                "defeated".into(),
                if is_won { borgs.clone() } else { Array::new() }.into(),
            ),
            ("hurt".into(), Array::new().into()),
            ("seen".into(), borgs.into()),
            ("beside".into(), Array::from([self.mission.ally.into()]).into()),
            ("against".into(), Array::new().into()),
        ])
    }

    fn finish(&mut self, battle: BattleRecord) {
        self.record.finish(&self.mission.id, battle);
        *self.losses.entry(self.mission.id.clone()).or_default() += u32::from(!battle.is_won);
    }
}

fn defeated(seen: &SeenBorg) -> Dynamic {
    Dynamic::from_map(Map::from([
        ("borg".into(), seen.borg.clone().into()),
        ("colour".into(), seen.colour.clone().into()),
        ("count".into(), DEFEATS.into()),
    ]))
}

/// Whether the player can go to the garage and has never been there.
fn is_called_to_garage(memory: &Dynamic) -> bool {
    ["awaits_garage", "builds_force"]
        .into_iter()
        .all(|name| part(memory, &["campaign", name]).as_bool().unwrap_or_default())
}

/// Whether the player is on the map and can go somewhere else.
fn can_leave(memory: &Dynamic) -> bool {
    word(memory, &["state"]) == "map" && word(memory, &["map", "state"]) == "outside"
}

/// Whether a battle stands still while someone teaches the player something.
fn is_taught(memory: &Dynamic) -> bool {
    !part(memory, &["lesson"]).is_unit()
}

/// The mission the campaign leaves for, the first borg of the force fighting it.
fn chosen_mission(memory: &Dynamic) -> ChosenMission {
    let force = number(memory, &["campaign", "force"]).to_string();
    let units = list(memory, &["campaign", "forces", &force, "units"]);
    let ally = number(memory, &["campaign", "ally"]);
    ChosenMission {
        id: word(memory, &["mission"]),
        ally,
        ally_squad: number(memory, &["campaign", "squads", &format!("commander_{ally:02}")]),
        fought: units.into_iter().take(1).collect(),
    }
}
