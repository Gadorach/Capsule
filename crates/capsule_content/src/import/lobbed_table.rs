use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use super::binding::LobbedBindings;
use super::joint_axis::joint_axis;
use super::unit_sounds::shot_sound;
use crate::definition::borg::combat::{
    HomingDefinition, LobDefinition, LobHinge, LobRaising, ProjectileDefinition, ProjectilePiece,
};

const RECORD_SIZE: u32 = 0x50;
const PIECE: u32 = 0x00;
const JOINT: u32 = 0x02;
const SWING: u32 = 0x03;
const OFFSET: u32 = 0x04;
const SPEED: u32 = 0x10;
const GRAVITY: u32 = 0x14;
const HOMING_PERIOD: u32 = 0x18;
const HOMING_TURN: u32 = 0x1c;
const LEAST_GRAVITY: u32 = 0x20;
const GREATEST_GRAVITY: u32 = 0x24;
const GRAVITY_STEP: u32 = 0x28;
const HOMING_RELEASE: u32 = 0x2c;
const TARGET_OFFSET: u32 = 0x30;
const STRETCH: u32 = 0x3c;
const DIRECTION: u32 = 0x48;
const IS_REVERSED: u32 = 0x49;
const MUZZLE: u32 = 0x4c;
const SOUND: u32 = 0x4e;

/// Bit of a piece that is in the file of the model of the borg.
const OWN_PIECE: u16 = 0x4000;
/// First direction that is raised to come down on the target, the axis of the root joint being the rest.
const RAISED: u8 = 3;
/// The axis of the root joint that each raised axis turns around.
const RAISING_AXES: [u8; 3] = [2, 0, 0];

/// Reads a record of a table of lobbed objects.
pub(super) fn read_lobbed(
    executable: &DolExecutable,
    table: Address,
    record: u32,
    bindings: &LobbedBindings,
    swing_name: impl Fn(usize) -> String,
) -> Result<ProjectileDefinition, DolExecutableError> {
    let field = |field: u32| table.offset(record * RECORD_SIZE + field);
    let piece = executable.u16(field(PIECE))?;
    let direction = executable.u8(field(DIRECTION))?;
    let is_reversed = executable.u8(field(IS_REVERSED))? != 0;
    let raised = direction.checked_sub(RAISED);
    let raising = raised
        .and_then(|axis| RAISING_AXES.get(usize::from(axis)))
        .and_then(|&around| joint_axis(around, false));
    let period = executable.u32(field(HOMING_PERIOD))?;
    let homing = HomingDefinition {
        delay: period,
        period,
        turn: executable.f32(field(HOMING_TURN))?,
        release_distance: executable.f32(field(HOMING_RELEASE))?,
        turns_back: true,
        needs_aim: false,
        releases_at_surface: true,
    };
    Ok(ProjectileDefinition {
        joint: usize::try_from(executable.i8(field(JOINT))?).ok(),
        offset: executable.vector3(field(OFFSET))?,
        axis: joint_axis(raised.unwrap_or(direction), is_reversed),
        target_offset: executable.vector3(field(TARGET_OFFSET))?,
        homing: (period > 0).then_some(homing),
        lob: Some(LobDefinition {
            gravity: executable.f32(field(GRAVITY))?,
            greatest_angle: bindings.greatest_angle,
            least_gravity: executable.f32(field(LEAST_GRAVITY))?,
            greatest_gravity: executable.f32(field(GREATEST_GRAVITY))?,
            gravity_step: executable.f32(field(GRAVITY_STEP))?,
            unaimed_gain: 0.0,
            raising: raising.map(|around| LobRaising {
                hinge: Some(LobHinge {
                    joint: bindings.root_joint,
                    around,
                }),
            }),
        }),
        piece: Some(ProjectilePiece {
            stretch: executable.vector3(field(STRETCH))?,
            spin: bindings.spin,
            ..ProjectilePiece::still(
                (piece & OWN_PIECE == 0).then(|| bindings.scene.clone()),
                usize::from(piece & !OWN_PIECE),
            )
        }),
        sound: shot_sound(executable.i8(field(SOUND))?.into()),
        is_pulled: true,
        muzzle: usize::try_from(executable.i8(field(MUZZLE))?).ok(),
        ..ProjectileDefinition::straight(
            executable.f32(field(SPEED))?,
            bindings.lifetime,
            swing_name(executable.u8(field(SWING))?.into()),
        )
    })
}
