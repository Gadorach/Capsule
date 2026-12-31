use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use super::binding::ThrownBindings;
use super::joint_axis::joint_axis;
use crate::definition::borg::combat::{
    HomingDefinition, ProjectileDefinition, ProjectilePiece, UnaimedDirection,
};

const RECORD_SIZE: u32 = 0x34;
const JOINT: u32 = 0x02;
const SWING: u32 = 0x03;
const OFFSET: u32 = 0x04;
const SPEED: u32 = 0x10;
const HOMING_PERIOD: u32 = 0x14;
const HOMING_TURN: u32 = 0x18;
const HOMING_RELEASE: u32 = 0x1c;
const DIRECTION: u32 = 0x2c;
const IS_REVERSED: u32 = 0x2e;
const AIM_ANGLE: u32 = 0x30;

/// Number of records before the list of the pieces that show them.
const RECORD_COUNT: u32 = 5;

/// Reads a record of the table of the thrown weapons, for a borg of the family that throws them.
pub(super) fn read_thrown(
    executable: &DolExecutable,
    table: Address,
    (record, variant): (u32, u32),
    bindings: &ThrownBindings,
    swing_name: impl Fn(usize) -> String,
) -> Result<ProjectileDefinition, DolExecutableError> {
    let field = |field: u32| table.offset(record * RECORD_SIZE + field);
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
    let direction = executable.u16(field(DIRECTION))?.try_into().unwrap_or(u8::MAX);
    let piece = executable.i8(table.offset(RECORD_COUNT * RECORD_SIZE + variant))?;
    Ok(ProjectileDefinition {
        joint: usize::try_from(executable.i8(field(JOINT))?).ok(),
        offset: executable.vector3(field(OFFSET))?,
        axis: joint_axis(direction, executable.u16(field(IS_REVERSED))? != 0),
        unaimed: UnaimedDirection::Front,
        aim_angle: executable.f32(field(AIM_ANGLE))?,
        homing: (period > 0).then_some(homing),
        leaves_double: bindings.of_double.contains(&record),
        piece: usize::try_from(piece).ok().map(|piece| ProjectilePiece {
            spin: bindings.spin,
            ..ProjectilePiece::still(None, piece)
        }),
        sound: Some(bindings.sound.clone()),
        is_pulled: true,
        moves_at_once: true,
        marks_walls: true,
        ..ProjectileDefinition::straight(
            executable.f32(field(SPEED))?,
            bindings.lifetime,
            swing_name(executable.u8(field(SWING))?.into()),
        )
    })
}
