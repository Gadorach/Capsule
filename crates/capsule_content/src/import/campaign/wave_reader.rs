use capsule_disc::executable::{Address, DolExecutable};

use super::battle_reader::read_start;
use super::identifiers::{commander_id, group_id};
use crate::definition::battle::{Engagement, Refusal, WaveAct, WaveSource, WaveStep, WaveUnit};
use crate::definition::common::DefinitionId;
use crate::import::ImportError;
use crate::import::borg_names::BorgNames;
use crate::import::record::bits;

const STEP_SIZE: u32 = 0x20;
const DELAY: u32 = 0x00;
const WAIT: u32 = 0x02;
const MOST_UNITS: u32 = 0x04;
const MOST_SPECIAL: u32 = 0x06;
const BORG: u32 = 0x08;
const ACT: u32 = 0x0a;
const COMMANDER: u32 = 0x0b;
const SKILL: u32 = 0x0c;
const ENGAGEMENT: u32 = 0x0d;
const REFUSALS: u32 = 0x0e;
const SPECIAL: u32 = 0x0f;
const MARKED: u32 = 0x10;
const FACING: u32 = 0x11;
const PLACE: u32 = 0x14;

/// Fields of the steps that are not units.
const STOPS: u32 = 0x0b;
const TEXT: u32 = 0x0c;
const SHOWS_FACE: u32 = 0x0d;
const WAITS: u32 = 0x0e;
const JOINT: u32 = 0x10;
const DISTANCE: u32 = 0x14;
const TICKS: u32 = 0x18;

const LAST_DELAY: i16 = -1;
const REPEATS: i16 = 0x7fff;
/// Marks the number of a group instead of the one of a borg.
const IS_GROUP: u16 = 0x8000;
const NO_COMMANDER: i8 = 0x0e;
const YES: u8 = 1;
const LOW_BITS: u8 = 0x0f;
const HIGH_BITS: u8 = 0xf0;

const PAUSE: u8 = b'p';
const NOTHING: u8 = b'q';
const MUSIC: u8 = b'r';
const WATCH: u8 = b's';
const SPEAK: u8 = b't';
const SILENCE: u8 = b'v';
const END_SILENCE: u8 = b'u';

/// What the units try to do, in the order of the numbers of the disc.
const ENGAGEMENTS: [Engagement; 11] = [
    Engagement::Fight,
    Engagement::Hold,
    Engagement::Wait,
    Engagement::Guard,
    Engagement::HuntMarked,
    Engagement::Escort,
    Engagement::HuntPlayers,
    Engagement::HuntMachines,
    Engagement::HoldHigh,
    Engagement::HoldStill,
    Engagement::FightGiant,
];
/// What the units never do, with the bit that tells it.
const REFUSED: [(u8, Refusal); 6] = [
    (0x01, Refusal::Shot),
    (0x02, Refusal::Strike),
    (0x04, Refusal::QuickShot),
    (0x08, Refusal::QuickStrike),
    (0x10, Refusal::Dodge),
    (0x40, Refusal::Assist),
];

/// Reads what comes during the battles.
pub(super) struct WaveReader<'a> {
    pub(super) executable: &'a DolExecutable,
    /// The names of the borgs, one that comes being sometimes what another one turns into.
    pub(super) borg_names: &'a BorgNames,
}

impl WaveReader<'_> {
    /// A list of steps.
    pub(super) fn read(&self, list: Address) -> Result<Vec<WaveStep>, ImportError> {
        let mut steps = Vec::new();
        let mut next = list;
        loop {
            let delay = self.executable.i16(next.offset(DELAY))?;
            if delay == LAST_DELAY {
                return Ok(steps);
            }
            let step = self.step(next, delay)?;
            let is_last = delay == REPEATS;
            steps.push(step);
            if is_last {
                return Ok(steps);
            }
            next = next.offset(STEP_SIZE);
        }
    }

    fn step(&self, record: Address, delay: i16) -> Result<WaveStep, ImportError> {
        let count = |at| -> Result<u32, ImportError> {
            let count = self.executable.i16(record.offset(at))?;
            Ok(u32::try_from(count).unwrap_or_default())
        };
        if delay == REPEATS {
            return Ok(WaveStep {
                delay: 0,
                wait: 0,
                most_units: u32::MAX,
                most_special: u32::MAX,
                act: WaveAct::Repeat {
                    steps: count(WAIT)? as usize,
                },
            });
        }
        Ok(WaveStep {
            delay: u32::try_from(delay).unwrap_or_default(),
            wait: count(WAIT)?,
            most_units: count(MOST_UNITS)?,
            most_special: count(MOST_SPECIAL)?,
            act: self.act(record)?,
        })
    }

    fn act(&self, record: Address) -> Result<WaveAct, ImportError> {
        let byte = |at| self.executable.u8(record.offset(at));
        let decimal = |at| self.executable.f32(record.offset(at));
        Ok(match byte(ACT)? {
            SILENCE => WaveAct::Silence {
                commander: self.commander(record)?,
            },
            END_SILENCE => WaveAct::EndSilence {
                commander: self.commander(record)?,
            },
            SPEAK => WaveAct::Speak {
                commander: commander_id(byte(COMMANDER)?.into())?,
                text: byte(TEXT)?.into(),
                shows_face: byte(SHOWS_FACE)? != 0,
                waits: byte(WAITS)? != 0,
            },
            WATCH => WaveAct::Watch {
                borg: self.borg_names.of(self.executable.u16(record.offset(BORG))?)?,
                joint: byte(JOINT)?.into(),
                distance: decimal(DISTANCE)?,
                ticks: decimal(TICKS)? as u32,
                stops: byte(STOPS)? != 0,
            },
            MUSIC => WaveAct::Music {
                number: byte(COMMANDER)?.into(),
            },
            PAUSE | NOTHING => WaveAct::Nothing,
            level => WaveAct::Send(self.unit(record, level)?),
        })
    }

    fn unit(&self, record: Address, level: u8) -> Result<WaveUnit, ImportError> {
        let byte = |at| self.executable.u8(record.offset(at));
        let number = self.executable.u16(record.offset(BORG))?;
        let skill = byte(SKILL)?;
        Ok(WaveUnit {
            source: if number & IS_GROUP == 0 {
                WaveSource::Borg(self.borg_names.of(number)?)
            } else {
                WaveSource::Group(group_id((number & !IS_GROUP).into())?)
            },
            level: level.into(),
            commander: self.commander(record)?,
            skill: bits(skill, LOW_BITS),
            manner: bits(skill, HIGH_BITS),
            engagement: engagement(byte(ENGAGEMENT)?),
            refusals: refusals(byte(REFUSALS)?),
            is_special: byte(SPECIAL)? == YES,
            is_marked: byte(MARKED)? == YES,
            start: read_start(self.executable, record.offset(PLACE), record.offset(FACING))?,
        })
    }

    /// Who a step is about, a negative number standing for everyone.
    fn commander(&self, record: Address) -> Result<Option<DefinitionId>, ImportError> {
        let number = self.executable.i8(record.offset(COMMANDER))?;
        if number == NO_COMMANDER {
            return Ok(None);
        }
        let number = u32::try_from(number).ok();
        Ok(number.map(commander_id).transpose()?)
    }
}

/// What a unit tries to do, an unknown number standing for the usual fight.
fn engagement(number: u8) -> Engagement {
    ENGAGEMENTS.get(usize::from(number)).copied().unwrap_or_default()
}

fn refusals(bits: u8) -> Vec<Refusal> {
    let refused = REFUSED.iter().filter(|(bit, _)| bits & bit != 0);
    refused.map(|&(_, refusal)| refusal).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unit_refuses_what_its_bits_tell() {
        assert_eq!(refusals(0x60), [Refusal::Assist]);
        assert_eq!(
            refusals(0x73),
            [Refusal::Shot, Refusal::Strike, Refusal::Dodge, Refusal::Assist]
        );
    }

    #[test]
    fn an_unknown_engagement_is_a_fight() {
        assert_eq!(engagement(9), Engagement::HoldStill);
        assert_eq!(engagement(200), Engagement::Fight);
    }
}
