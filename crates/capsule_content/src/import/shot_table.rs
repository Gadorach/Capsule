use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use super::{ImportError, ShotBindings};
use crate::definition::common::DefinitionId;
use crate::definition::{CameraShot, CameraShots, ShotFrame};

const SHOT_SIZE: u32 = 0x20;
const SHOT_TICKS: u32 = 0x02;
const SHOT_FRAME: u32 = 0x03;
const SHOT_WAITS_FOR_TOUCH: u32 = 0x04;
const SHOT_OUTLASTS: u32 = 0x05;
const SHOT_STEERS: u32 = 0x06;
const SHOT_PITCH: u32 = 0x08;
const SHOT_START: u32 = 0x0c;
const SHOT_TURN: u32 = 0x0e;
const SHOT_DISTANCE: u32 = 0x10;
const SHOT_DRIFT: u32 = 0x14;

const FRAMES_BOTH: u8 = 0;
const FRAMES_UNIT: u8 = 1;

/// Shots a group draws from.
const GROUP_SIZE: u32 = 4;
/// Position of the first group, after the lists that depend on the weapon of a unit.
const FIRST_GROUP: u32 = 0x10;

const DEGREES_PER_UNIT: f32 = 360.0 / 65_536.0;
const HUNDREDTHS: f32 = 100.0;

/// Reads the ways the camera shows what the units do.
pub(super) struct ShotTable<'a> {
    pub(super) executable: &'a DolExecutable,
    /// The shots.
    pub(super) shots: Address,
    /// The groups, as lists of numbers of shots.
    pub(super) groups: Address,
    pub(super) bindings: &'a ShotBindings,
}

impl ShotTable<'_> {
    /// The groups, by the identifiers they are given.
    pub(super) fn read(&self) -> Result<Vec<(DefinitionId, CameraShots)>, ImportError> {
        let groups = self.bindings.ids.iter().zip(0..);
        groups
            .map(|(id, group)| Ok((id.clone(), self.group(group)?)))
            .collect()
    }

    fn group(&self, group: u32) -> Result<CameraShots, DolExecutableError> {
        let first = self.groups.offset(FIRST_GROUP + group * GROUP_SIZE);
        let numbers = (0..GROUP_SIZE).map(|position| self.executable.u8(first.offset(position)));
        let mut numbers = numbers.collect::<Result<Vec<_>, _>>()?;
        if numbers.windows(2).all(|pair| pair[0] == pair[1]) {
            numbers.truncate(1);
        }
        let shots = numbers.into_iter().map(|number| self.shot(number.into()));
        Ok(CameraShots {
            shots: shots.collect::<Result<_, _>>()?,
        })
    }

    fn shot(&self, number: u32) -> Result<CameraShot, DolExecutableError> {
        let shot = self.shots.offset(number * SHOT_SIZE);
        let byte = |at| self.executable.u8(shot.offset(at));
        let angle = |at| {
            Ok::<_, DolExecutableError>(f32::from(self.executable.i16(shot.offset(at))?) * DEGREES_PER_UNIT)
        };
        Ok(CameraShot {
            frame: match byte(SHOT_FRAME)? {
                FRAMES_BOTH => ShotFrame::Both,
                FRAMES_UNIT => ShotFrame::Unit,
                _ => ShotFrame::Target,
            },
            ticks: match byte(SHOT_TICKS)? {
                0 => self.bindings.longest_ticks,
                ticks => ticks.into(),
            },
            waits_for_touch: byte(SHOT_WAITS_FOR_TOUCH)? != 0,
            outlasts: byte(SHOT_OUTLASTS)? != 0,
            steers: byte(SHOT_STEERS)? != 0,
            pitch: angle(SHOT_PITCH)?,
            start: angle(SHOT_START)?,
            turn: angle(SHOT_TURN)?,
            distance: self.executable.f32(shot.offset(SHOT_DISTANCE))?,
            drift: self.executable.f32(shot.offset(SHOT_DRIFT))? / HUNDREDTHS,
        })
    }
}
