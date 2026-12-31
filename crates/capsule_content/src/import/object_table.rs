use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use super::binding::ObjectBindings;
use super::joint_axis::joint_axis;
use super::unit_sounds::shot_sound;
use crate::definition::borg::combat::{
    HomingDefinition, ProjectileDefinition, ProjectilePiece, UnaimedDirection,
};

const RECORD_SIZE: u32 = 0x38;
const PIECE: u32 = 0x00;
const JOINT: u32 = 0x02;
const SWING: u32 = 0x03;
const OFFSET: u32 = 0x04;
const SPEED: u32 = 0x10;
const HOMING_PERIOD: u32 = 0x14;
const HOMING_TURN: u32 = 0x18;
const HOMING_RELEASE: u32 = 0x1c;
const STRETCH: u32 = 0x20;
const AIM_ANGLE: u32 = 0x2c;
const DIRECTION: u32 = 0x30;
const IS_REVERSED: u32 = 0x31;
const MUZZLE: u32 = 0x32;
const LEVELLING: u32 = 0x33;
const SOUND: u32 = 0x34;

/// Bit of a piece that is in the file of the model of the borg.
const OWN_PIECE: u16 = 0x4000;
/// Levelling of an object that leaves level when it is not aimed.
const LEVEL: u8 = 2;

/// Reads a record of a table of objects.
pub(super) fn read_object(
    executable: &DolExecutable,
    table: Address,
    record: u32,
    bindings: &ObjectBindings,
    swing_name: impl Fn(usize) -> String,
) -> Result<ProjectileDefinition, DolExecutableError> {
    let field = |field: u32| table.offset(record * RECORD_SIZE + field);
    let piece = executable.u16(field(PIECE))?;
    let direction = executable.u8(field(DIRECTION))?;
    let is_reversed = executable.u8(field(IS_REVERSED))? != 0;
    let period = executable.u32(field(HOMING_PERIOD))?;
    let homing = HomingDefinition {
        delay: period,
        period,
        turn: executable.f32(field(HOMING_TURN))?,
        release_distance: executable.f32(field(HOMING_RELEASE))?,
        turns_back: true,
        needs_aim: true,
        releases_at_surface: true,
    };
    Ok(ProjectileDefinition {
        joint: usize::try_from(executable.i8(field(JOINT))?).ok(),
        offset: executable.vector3(field(OFFSET))?,
        axis: joint_axis(direction, is_reversed),
        unaimed: if executable.u8(field(LEVELLING))? == LEVEL {
            UnaimedDirection::LevelAxis
        } else {
            UnaimedDirection::Axis
        },
        aim_angle: executable.f32(field(AIM_ANGLE))?,
        homing: (period > 0).then_some(homing),
        piece: Some(ProjectilePiece {
            stretch: executable.vector3(field(STRETCH))?,
            spin: bindings.spin,
            ..ProjectilePiece::still(
                (piece & OWN_PIECE == 0).then(|| bindings.scene.clone()),
                usize::from(piece & !OWN_PIECE),
            )
        }),
        sound: shot_sound(executable.i16(field(SOUND))?),
        is_pulled: true,
        muzzle: usize::try_from(executable.i8(field(MUZZLE))?).ok(),
        marks_walls: true,
        ..ProjectileDefinition::straight(
            executable.f32(field(SPEED))?,
            bindings.lifetime,
            swing_name(executable.u8(field(SWING))?.into()),
        )
    })
}
