use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use super::binding::BeamBindings;
use super::joint_axis::joint_axis;
use super::unit_sounds::shot_sound;
use crate::asset::PictureReference;
use crate::definition::borg::combat::{BeamDefinition, HomingDefinition, ProjectileDefinition};

const RECORD_SIZE: u32 = 0x44;
const PIECE: u32 = 0x00;
const JOINT: u32 = 0x01;
const SWING: u32 = 0x02;
const MUZZLE: u32 = 0x03;
const OFFSET: u32 = 0x04;
const TARGET_OFFSET: u32 = 0x10;
const DIRECTION: u32 = 0x1c;
const DIRECTION_SIGN: u32 = 0x1d;
const HOMING_DELAY: u32 = 0x1e;
const HOMING_PERIOD: u32 = 0x1f;
const HOMING_TURN: u32 = 0x20;
const HOMING_RELEASE: u32 = 0x28;
const SPEED: u32 = 0x2c;
const ACCELERATION: u32 = 0x30;
const MAXIMUM_SPEED: u32 = 0x34;
const LENGTH: u32 = 0x38;
const WIDTH: u32 = 0x3c;
const SOUND: u32 = 0x40;

/// Bit of the direction of a beam that is aimed at its target.
const AIMED: u8 = 0x80;
/// Bit of the direction of a beam that follows the front of its unit when it has no target.
const FRONT: u8 = 0x40;
/// Bits of the axis of the joint a beam follows otherwise.
const AXIS: u8 = 0x7f;
/// Angle that lets a projectile leave in any direction.
const ANY_DIRECTION: f32 = 180.0;

/// Reads a record of a table of beams.
pub(super) fn read_beam(
    executable: &DolExecutable,
    table: Address,
    record: u32,
    bindings: &BeamBindings,
    swing_name: impl Fn(usize) -> String,
) -> Result<ProjectileDefinition, DolExecutableError> {
    let field = |field: u32| table.offset(record * RECORD_SIZE + field);
    let direction = executable.u8(field(DIRECTION))?;
    let is_aimed = direction & AIMED != 0;
    let follows_front = is_aimed && direction & FRONT != 0;
    let axis = joint_axis(direction & AXIS, executable.i8(field(DIRECTION_SIGN))? < 0);
    let homing = HomingDefinition {
        delay: executable.u8(field(HOMING_DELAY))?.into(),
        period: executable.u8(field(HOMING_PERIOD))?.into(),
        turn: executable.f32(field(HOMING_TURN))?,
        release_distance: executable.f32(field(HOMING_RELEASE))?,
        turns_back: false,
        needs_aim: false,
        releases_at_surface: false,
    };
    Ok(ProjectileDefinition {
        joint: usize::try_from(executable.i8(field(JOINT))?).ok(),
        offset: executable.vector3(field(OFFSET))?,
        acceleration: executable.f32(field(ACCELERATION))?,
        maximum_speed: Some(executable.f32(field(MAXIMUM_SPEED))?),
        size: executable.f32(field(WIDTH))? / bindings.piece_width,
        axis: axis.filter(|_| !follows_front),
        aim_angle: if is_aimed { ANY_DIRECTION } else { 0.0 },
        target_offset: executable.vector3(field(TARGET_OFFSET))?,
        homing: (homing.period > 0).then_some(homing),
        beam: Some(BeamDefinition {
            picture: PictureReference {
                scene: bindings.scene.clone(),
                piece: executable.u8(field(PIECE))?.into(),
            },
            piece_length: bindings.piece_length,
            length: executable.f32(field(LENGTH))?,
        }),
        sound: shot_sound(executable.i16(field(SOUND))?),
        muzzle: usize::try_from(executable.i8(field(MUZZLE))?).ok(),
        is_pulled: true,
        ..ProjectileDefinition::straight(
            executable.f32(field(SPEED))?,
            bindings.lifetime,
            swing_name(executable.u8(field(SWING))?.into()),
        )
    })
}
