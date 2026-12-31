use capsule_disc::executable::{Address, DolExecutable};

use super::CampaignTables;
use super::identifiers::commander_id;
use super::number_list::read_borgs;
use super::wave_reader::WaveReader;
use crate::definition::battle::{
    BattleEnding, BattlePlan, CommanderPlan, Facing, FacingTarget, NamedPlace, Place, SquadMember, StartPlan,
    TeamPlan, TimeOut, WaveStep,
};
use crate::definition::common::DefinitionId;
use crate::import::ImportError;
use crate::import::borg_names::BorgNames;
use crate::import::record::bits;

const POINTER_SIZE: u32 = 4;
const TEAM_COUNT: u32 = 2;
/// Lists of waves of each team.
const TRACK_COUNT: u32 = 2;

const OPPONENTS: u32 = 0x00;
const OPPONENT_COUNT: u32 = 5;
const OPPONENT_NUMBER_SIZE: u32 = 2;
const PLAYER_PLACE: u32 = 0x0c;
const ALLY_PLACE: u32 = 0x18;
const PLAYER_FACING: u32 = 0x24;
const ALLY_FACING: u32 = 0x25;
const TIME: u32 = 0x26;
const OPTIONS: u32 = 0x28;
const OWN_MARKED: u32 = 0x2a;
const OPPONENT_MARKED: u32 = 0x2b;
/// Number of the row of the damage multipliers of the first team, that of the other one coming next.
const HANDICAPS: u32 = 0x2c;
const MUSIC: u32 = 0x2e;

const TICKS_IN_A_SECOND: u32 = 60;

const PLAYER_ENERGY: u16 = 0x01;
const OPPONENT_ENERGY: u16 = 0x02 | HOLDS_OUT;
const LOSES_MARKED: u16 = 0x04;
const BEATS_MARKED: u16 = 0x08;
const WINS_AT_TIME_OUT: u16 = 0x10;
const LOSES_AT_TIME_OUT: u16 = 0x20;
const HOLDS_OUT: u16 = 0x40;

/// Numbers of the texts that tell how to win.
const BEAT_EVERYONE: u32 = 0;
const BEAT_THE_MARKED: u32 = 1;
const HOLD_OUT: u32 = 2;

const OPPONENT_SIZE: u32 = 0x14;
const COMMANDER: u32 = 0x00;
const SKILL: u32 = 0x01;
const SQUAD: u32 = 0x02;
const LEVEL: u32 = 0x03;
const OPPONENT_PLACE: u32 = 0x04;
const OPPONENT_FACING: u32 = 0x10;

const LOW_BITS: u8 = 0x0f;
const HIGH_BITS: u8 = 0xf0;
const ANGLE_BITS: u8 = 0xf8;
const ARRIVAL_BITS: u8 = 0x03;
const FACES_CENTRE: u8 = 0x78;
const FACES_PLAYER: u8 = 0x38;
const FACES_ALLY: u8 = 0x18;
/// Angles that fill a turn.
const TURN: f32 = 256.0;
const FULL_TURN: f32 = 360.0;
/// Coordinate that stands for a place near an ally.
const NEAR_ALLY: f32 = 10_000.0;

/// Reads the battles of the missions.
pub(super) struct BattleReader<'a> {
    pub(super) executable: &'a DolExecutable,
    pub(super) tables: &'a CampaignTables,
    pub(super) borg_names: &'a BorgNames,
}

impl BattleReader<'_> {
    /// The battle of a mission, which is on `stage`.
    pub(super) fn read(&self, mission: u32, stage: DefinitionId) -> Result<BattlePlan, ImportError> {
        let executable = self.executable;
        let battle = executable
            .table_pointer(self.tables.battles, mission)?
            .ok_or(ImportError::MissingBattle { mission })?;
        let options = executable.u16(battle.offset(OPTIONS))?;
        let has = |mask| options & mask != 0;
        let count = |mask, at| -> Result<Option<u32>, ImportError> {
            Ok(if has(mask) {
                Some(executable.u8(battle.offset(at))?.into())
            } else {
                None
            })
        };
        let seconds = u32::from(executable.u16(battle.offset(TIME))?);
        let ending = BattleEnding {
            time: (seconds > 0).then_some((seconds + 1) * TICKS_IN_A_SECOND - 1),
            time_out: if has(WINS_AT_TIME_OUT) {
                Some(TimeOut::Win)
            } else {
                has(LOSES_AT_TIME_OUT).then_some(TimeOut::Lose)
            },
        };

        let mut teams = Vec::new();
        for team in 0..TEAM_COUNT {
            let is_own = team == 0;
            let commanders = if is_own {
                self.players(battle)?
            } else {
                self.opponents(battle)?
            };
            teams.push(TeamPlan {
                commanders,
                waves: self.waves(mission, team)?,
                has_energy: has(if is_own { PLAYER_ENERGY } else { OPPONENT_ENERGY }),
                energy: None,
                only_players_cost: is_own,
                outlives_squads: false,
                marked_to_lose: if is_own {
                    count(LOSES_MARKED, OWN_MARKED)?
                } else {
                    count(BEATS_MARKED, OPPONENT_MARKED)?
                },
                seeks_players: !is_own,
                besieges: true,
                handicap: Some(executable.u8(battle.offset(HANDICAPS + team))?.into()),
                halves_machine: is_own,
                gathers_by_commander: is_own,
            });
        }
        Ok(BattlePlan {
            wave_colours: Vec::new(),
            mission: None,
            stage,
            obstacles: None,
            rules: None,
            music: Some(executable.u8(battle.offset(MUSIC))?.into()),
            objective: Some(if has(BEATS_MARKED) {
                BEAT_THE_MARKED
            } else if has(HOLDS_OUT) {
                HOLD_OUT
            } else {
                BEAT_EVERYONE
            }),
            commanders_speak: true,
            ending,
            teams,
        })
    }

    /// The player, then the ally, without their borgs.
    fn players(&self, battle: Address) -> Result<Vec<CommanderPlan>, ImportError> {
        [(PLAYER_PLACE, PLAYER_FACING), (ALLY_PLACE, ALLY_FACING)]
            .into_iter()
            .enumerate()
            .map(|(position, (place, facing))| {
                Ok(CommanderPlan {
                    is_player: position == 0,
                    start: read_start(self.executable, battle.offset(place), battle.offset(facing))?,
                    ..CommanderPlan::default()
                })
            })
            .collect()
    }

    fn opponents(&self, battle: Address) -> Result<Vec<CommanderPlan>, ImportError> {
        let mut opponents = Vec::new();
        for position in 0..OPPONENT_COUNT {
            let number = battle.offset(OPPONENTS + position * OPPONENT_NUMBER_SIZE);
            if let Ok(number) = u32::try_from(self.executable.i16(number)?) {
                opponents.push(self.opponent(self.tables.opponents.offset(number * OPPONENT_SIZE))?);
            }
        }
        Ok(opponents)
    }

    fn opponent(&self, record: Address) -> Result<CommanderPlan, ImportError> {
        let byte = |at| self.executable.u8(record.offset(at));
        let skill = byte(SKILL)?;
        let squad = self
            .executable
            .table_pointer(self.tables.opponent_squads, byte(SQUAD)?.into())?;
        let borgs = squad.map_or(Ok(Vec::new()), |squad| {
            read_borgs(self.executable, self.borg_names, squad)
        })?;
        let start = read_start(
            self.executable,
            record.offset(OPPONENT_PLACE),
            record.offset(OPPONENT_FACING),
        )?;
        Ok(CommanderPlan {
            commander: Some(commander_id(byte(COMMANDER)?.into())?),
            is_player: false,
            port: None,
            has_stand_in: false,
            view: None,
            squad: borgs
                .into_iter()
                .map(|borg| SquadMember {
                    borg,
                    colour: None,
                    level: None,
                    health: None,
                })
                .collect(),
            repeats: false,
            start,
            level: byte(LEVEL)?.into(),
            skill: bits(skill, LOW_BITS),
            manner: bits(skill, HIGH_BITS),
        })
    }

    fn waves(&self, mission: u32, team: u32) -> Result<Vec<Vec<WaveStep>>, ImportError> {
        let reader = WaveReader {
            executable: self.executable,
            borg_names: self.borg_names,
        };
        let mut waves = Vec::new();
        for track in 0..TRACK_COUNT {
            let list = (mission * TEAM_COUNT + team) * TRACK_COUNT + track;
            let address = self.tables.waves.offset(list * POINTER_SIZE);
            if let Some(list) = self.executable.pointer(address)? {
                waves.push(reader.read(list)?);
            }
        }
        waves.retain(|steps| !steps.is_empty());
        Ok(waves)
    }
}

/// How a unit comes, from its place and the byte that tells where it looks.
pub(super) fn read_start(
    executable: &DolExecutable,
    place: Address,
    facing: Address,
) -> Result<StartPlan, ImportError> {
    let place = executable.vector3(place)?;
    let facing = executable.u8(facing)?;
    Ok(StartPlan {
        place: if place[0] == NEAR_ALLY {
            Place::Named(NamedPlace::NearAlly)
        } else {
            Place::At(place)
        },
        keeps_to_stage: false,
        height: if place[0] == NEAR_ALLY { place[1] } else { 0.0 },
        facing: match facing & ANGLE_BITS {
            FACES_CENTRE => Facing::Towards(FacingTarget::Centre),
            FACES_PLAYER => Facing::Towards(FacingTarget::Player),
            FACES_ALLY => Facing::Towards(FacingTarget::Ally),
            angle => Facing::Angle(f32::from(angle) / TURN * FULL_TURN),
        },
        arrival: bits(facing, ARRIVAL_BITS),
    })
}
