use std::collections::BTreeSet;

use capsule_disc::bytes::{ByteView, OutOfBounds};
use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use super::ImportError;
use super::clip_scales::read_clip_scales;
use super::collider::FootSphere;
use super::strike::StrikeFlags;
use crate::definition::borg::combat::{AttackRanges, HeadSweep, ReactionStyle, Resilience, RollStyle};
use crate::definition::borg::{
    AirJump, BodyDefinition, Boost, BorgCamera, BorgSheet, CarryRule, Circling, Dash, DashStep, EndView,
    Gauge, Gravity, Jetpack, Jump, MovementDefinition, RoleView, Run, SizeBounds, SpeedLimits, Walk,
};
use crate::definition::common::DefinitionId;

/// When a borg carries the others, by the number the disc gives; it never does with another number.
const CARRY_RULES: [CarryRule; 2] = [CarryRule::Large, CarryRule::Always];

/// Degrees in a unit of the angles of the disc.
pub(super) const DEGREES_PER_UNIT: f32 = 180.0 / 32768.0;

const NORMAL_SCALE: f32 = 1.0;
const WORD_SIZE: usize = 4;
const HALFWORD_SIZE: u32 = 2;

const BALANCE: usize = 0x00;
const WEIGHT: usize = 0x98;
const POISE: usize = 0x02;
const GAUGE_MAXIMUM: usize = 0x04;
const GAUGE_REFILL_DELAY: usize = 0x06;
const GAUGE_REFILL: usize = 0x08;
const GAUGE_JETPACK_START_COST: usize = 0x0a;
const GAUGE_JETPACK_TICK_COST: usize = 0x0c;
const GAUGE_BOOST_START_COST: usize = 0x0e;
const GAUGE_BOOST_TICK_COST: usize = 0x10;
const WALK_SPEEDS: usize = 0x18;
const RUN_SPEED: usize = 0x2c;
const RUN_TURN_RATE: usize = 0x30;
const JETPACK_TURN_RATE: usize = 0x34;
const BOOST_TURN_RATE: usize = 0x38;
const JUMP_SHORT_TICKS: usize = 0x3c;
const JUMP_HELD_TICKS: usize = 0x3d;
const JUMP_REST_TICKS: usize = 0x3e;
const AIR_JUMP_TICKS: usize = 0x3f;
const AIR_JUMP_REST_TICKS: usize = 0x40;
const IS_ON_JETS: usize = 0x41;
const JETPACK_ANGLE: usize = 0x42;
const JETPACK_THRUST: usize = 0x44;
const JUMP_SPEED: usize = 0x48;
const AIR_JUMP_SPEED: usize = 0x4c;
const JUMP_FORWARD_SPEED: usize = 0x50;
const AIR_CONTROL: usize = 0x54;
const BOOST_SPEED: usize = 0x58;
const BOOST_ACCELERATION: usize = 0x5c;
const BOOST_VERTICAL_SPEED: usize = 0x60;
const BOOST_TICKS: usize = 0x64;
const RISING_GRAVITY: usize = 0x68;
const FALLING_GRAVITY: usize = 0x6c;
const BOOST_GRAVITY: usize = 0x70;
const SPEED_LIMIT: usize = 0x74;
const RISE_LIMIT: usize = 0x78;
const TERMINAL_SPEED: usize = 0x7c;
const SHOT_RANGE: usize = 0x80;
const AID_RANGE: usize = 0x84;
const HANDICAP_CURVE: usize = 0x9c;
const HEALTH_CURVE: usize = 0x9d;
const ENERGY_CURVE: usize = 0x9e;
const AIR_JUMP_MAXIMUM: usize = 0x9f;
const LARGEST_SIZE: usize = 0xa1;
const SMALLEST_SIZE: usize = 0xa2;
const SIZE_SCALE: usize = 0xa3;
const WITHSTOOD_FLAGS: usize = 0xa8;
const OTHER_WITHSTOOD_FLAGS: usize = 0xaa;
const STRIKE_TURN_RATE: usize = 0xac;
const AIM_TURN_RATE: usize = 0xae;
const RETURN_DISTANCE: usize = 0xb7;
const CARRIES: usize = 0x182;
const CAMERA_HEIGHT: usize = 0xb8;
const CAMERA_MINIMUM_DISTANCE: usize = 0xc0;
const CAMERA_MAXIMUM_DISTANCE: usize = 0xc4;
const SECOND_CAMERA_HEIGHT: usize = 0xbc;
const SECOND_CAMERA_MINIMUM_DISTANCE: usize = 0xc8;
const SECOND_CAMERA_MAXIMUM_DISTANCE: usize = 0xcc;
const CAMERA_HIGHEST_TARGET: usize = 0xd0;
const CAMERA_LOWEST_TARGET: usize = 0xd4;
/// Distance from the camera to the plane the places of the target in the view are measured on.
const TARGET_PLANE: f32 = 0.2;
const END_VIEW_HEIGHT: usize = 0x190;
const END_VIEW_START_DISTANCE: usize = 0x194;
const END_VIEW_END_DISTANCE: usize = 0x198;
const END_VIEW_SIDES: [usize; 2] = [0x19c, 0x19e];
const DASH_FORWARD: usize = 0xf0;
const DASH_SIDE: usize = 0x100;
const DASH_BACK: usize = 0x110;
const CIRCLING_NEAR_DISTANCE: usize = 0x120;
const CIRCLING_FAR_DISTANCE: usize = 0x124;
const CIRCLING_ANGLE: usize = 0x12c;
const CIRCLING_FAR_ANGLE: usize = 0x130;
const HELPS_ALLIES: usize = 0xb6;
const RUSH_RANGE: usize = 0x134;
const RUSH_RANGE_IN_AIR: usize = 0x138;
const RUSH_RANGE_IN_BOOST: usize = 0x13c;
const NEAR_RANGE: usize = 0x140;
const NEAR_RANGE_IN_AIR: usize = 0x144;
const NEAR_RANGE_IN_BOOST: usize = 0x148;
/// Angles of the target the head turns the farthest for, then its farthest turns: left, right, up and down.
const HEAD_SEEN: usize = 0x15c;
const HEAD_TURNED: usize = 0x164;
const HEAD_YAW: [usize; 2] = [0x02, 0x00];
const HEAD_PITCH: [usize; 2] = [0x04, 0x06];
const SPECIAL_RANGE: usize = 0x14c;
const SPECIAL_RANGE_IN_AIR: usize = 0x150;
const SPECIAL_RANGE_IN_BOOST: usize = 0x154;
const IS_MUTE: usize = 0x183;
const SHEET_STYLE: usize = 0x1a0;
const SHEET_FLIGHT: usize = 0x1a1;
/// Whether the borg moves in the air in a way of its own.
const SHEET_FREE_FLIGHT: usize = 0x1a2;
const SHEET_JUMP: usize = 0x1a3;
const SHEET_STRENGTHS: usize = 0x1a4;
const SHEET_STRENGTH_COUNT: usize = 4;
const SHEET_ATTACKS: usize = 0x1a8;
const SHEET_ATTACK_COUNT: usize = 5;
/// What stands for a flight of its own among the ways to move in the air.
const FREE_FLIGHT: i32 = 6;

const DASH_ACCELERATION: usize = 0x04;
const DASH_MINIMUM_SPEED: usize = 0x08;
const DASH_HOLD_TICKS: usize = 0x0c;

const BODY_BUILD: u32 = 0x00;
const BODY_STANCE: u32 = 0x01;
const BODY_KEEPS_GUARD: u32 = 0x03;
const BODY_STAGGER: u32 = 0x04;
/// Ways to stagger of the borgs, by number, the other numbers being the usual one.
const REACTION_STYLES: [ReactionStyle; 9] = [
    ReactionStyle::Full,
    ReactionStyle::Floating,
    ReactionStyle::Floating,
    ReactionStyle::Rolling,
    ReactionStyle::Plain,
    ReactionStyle::Plain,
    ReactionStyle::Plain,
    ReactionStyle::Unmoved,
    ReactionStyle::Unmoved,
];
/// Ways to roll of the borgs, by the number of their way to stagger, the other numbers being the usual one.
const ROLL_STYLES: [RollStyle; 7] = [
    RollStyle::Repeated,
    RollStyle::Drifting,
    RollStyle::Drifting,
    RollStyle::Repeated,
    RollStyle::Turning,
    RollStyle::Facing,
    RollStyle::Reversed,
];
const BODY_FLAGS: u32 = 0x08;
const BODY_ENGINE: u32 = 0x11;
const BODY_HIP_HEIGHT: u32 = 0x44;
const BODY_ANKLE_HEIGHT: u32 = 0x48;
const BODY_HEIGHT: u32 = 0x4c;
const BODY_WIDTH: u32 = 0x50;
const BODY_HEAD_JOINT: u32 = 0x0f;
const BODY_STEP_HEIGHT: u32 = 0x54;
const BODY_MAXIMUM_SLOPE: u32 = 0xac;
const BODY_EDGE_SLOPE: u32 = 0xae;
const BODY_TURN_TICKS: u32 = 0xc0;
const SLIDES_FLAG: u32 = 0x01;
const DUST_FLAG: u32 = 0x04;
const SLIDING_STEP_FLAG: u32 = 0x08;
const FACES_AHEAD_FLAG: u32 = 0x20;
/// Joint whose height parts the hits that strike low from the others, whatever the borg.
const MIDDLE_JOINT: usize = 1;
/// Largest dimension of the usual borg.
const USUAL_DIMENSION: f32 = 167.76;
/// Stance of the borgs that have to stop before they leave again.
const STOPPING_STANCE: u8 = 0;
/// Stance of the borgs that set off on the other foot each time.
const STEPPING_STANCE: u8 = 4;
/// Bit of the borgs that always stop the same way.
const ONE_STOP_FLAG: u32 = 0x2;
/// Engine of the borgs that do not spend their gauge.
const NO_ENGINE: u8 = 0;

/// The game counts the first tick of an air jump apart.
const AIR_JUMP_FIRST_TICK: u32 = 1;

/// Numbers read from the statistics file of a borg and the body table of its family.
pub(super) struct BorgStatistics {
    pub(super) body: BodyDefinition,
    pub(super) movement: MovementDefinition,
    pub(super) camera: BorgCamera,
    /// Where the camera stays when the borg is in its second place.
    pub(super) second_view: RoleView,
    pub(super) resilience: Resilience,
    /// Flags of the strikes the borg withstands.
    pub(super) withstood: StrikeFlags,
    pub(super) ranges: AttackRanges,
    /// Largest turn of a unit that aims, in degrees.
    pub(super) aim_turn_rate: f32,
    /// Largest turn of a unit that goes to strike, in degrees.
    pub(super) strike_turn_rate: f32,
    /// Whether the borg does something for the allies it aims at.
    pub(super) helps_allies: bool,
    /// Position of the distance from an ally the borg comes back at.
    pub(super) return_distance: u32,
    /// Number of the build of the borg, which tells what its joints are for.
    pub(super) build: u8,
    /// How the head turns to the left, then downwards, for the borgs whose head follows their target.
    pub(super) head: [HeadSweep; 2],
    /// Number of the way the borg moves.
    pub(super) stance: u8,
    /// Whether the borg never says anything by itself.
    pub(super) is_mute: bool,
    pub(super) sheet: BorgSheet,
}

impl BorgStatistics {
    pub(super) fn read(
        borg: &DefinitionId,
        file: &[u8],
        executable: &DolExecutable,
        body: Address,
        feet: FootSphere,
    ) -> Result<Self, ImportError> {
        let file = ByteView::new(file);
        let short = |source| ImportError::ShortStatistics {
            borg: borg.clone(),
            source,
        };
        let height = executable.f32(body.offset(BODY_HEIGHT))?;
        let stagger = usize::from(executable.u8(body.offset(BODY_STAGGER))?);
        let [roll_pace, ..] = read_clip_scales(executable, body)?;
        let width = executable.f32(body.offset(BODY_WIDTH))?;
        Ok(Self {
            body: BodyDefinition {
                scale: NORMAL_SCALE,
                sizes: Some(SizeBounds {
                    scale: file.u8(SIZE_SCALE).map_err(short)?.into(),
                    least: file.u8(SMALLEST_SIZE).map_err(short)?.into(),
                    most: file.u8(LARGEST_SIZE).map_err(short)?.into(),
                }),
                height,
                width,
                bulk: height.max(width) / USUAL_DIMENSION,
                hip_height: executable.f32(body.offset(BODY_HIP_HEIGHT))?,
                ankle_height: executable.f32(body.offset(BODY_ANKLE_HEIGHT))?,
                centre_height: executable.f32(body.offset(BODY_HIP_HEIGHT))? + feet.height,
                foot_radius: feet.radius,
                foot_height: feet.height,
                head_joint: Some(executable.u8(body.offset(BODY_HEAD_JOINT))?.into()),
                trunk_joint: None,
                middle_joint: Some(MIDDLE_JOINT),
                step_height: executable.f32(body.offset(BODY_STEP_HEIGHT))?,
                weight: file.f32(WEIGHT).map_err(short)?,
                maximum_slope: angle(executable, body.offset(BODY_MAXIMUM_SLOPE))?,
                edge_slope: angle(executable, body.offset(BODY_EDGE_SLOPE))?,
                support: None,
                carries: CARRY_RULES
                    .get(usize::from(file.u8(CARRIES).map_err(short)?))
                    .copied()
                    .unwrap_or(CarryRule::Never),
            },
            movement: read_movement(file, BodyTraits::read(executable, body)?).map_err(short)?,
            camera: read_camera(file).map_err(short)?,
            second_view: read_second_view(file).map_err(short)?,
            resilience: Resilience {
                balance: file.u16(BALANCE).map_err(short)?.into(),
                poise: file.i16(POISE).map_err(short)?.into(),
                reaction: REACTION_STYLES.get(stagger).copied().unwrap_or_default(),
                roll: ROLL_STYLES.get(stagger).copied().unwrap_or_default(),
                roll_pace,
                keeps_guard: executable.u8(body.offset(BODY_KEEPS_GUARD))? != 0,
                handicap_curve: file.u8(HANDICAP_CURVE).map_err(short)?.into(),
                health_curve: file.u8(HEALTH_CURVE).map_err(short)?.into(),
                energy_curve: file.u8(ENERGY_CURVE).map_err(short)?.into(),
                withstands: BTreeSet::new(),
            },
            withstood: StrikeFlags {
                first: file.u16(WITHSTOOD_FLAGS).map_err(short)?,
                second: file.u16(OTHER_WITHSTOOD_FLAGS).map_err(short)?,
            },
            ranges: AttackRanges {
                shot: file.f32(SHOT_RANGE).map_err(short)?,
                aid: file.f32(AID_RANGE).map_err(short)?,
                near: file.f32(NEAR_RANGE).map_err(short)?,
                near_in_air: file.f32(NEAR_RANGE_IN_AIR).map_err(short)?,
                near_in_boost: file.f32(NEAR_RANGE_IN_BOOST).map_err(short)?,
                rush: file.f32(RUSH_RANGE).map_err(short)?,
                rush_in_air: file.f32(RUSH_RANGE_IN_AIR).map_err(short)?,
                rush_in_boost: file.f32(RUSH_RANGE_IN_BOOST).map_err(short)?,
                special: file.f32(SPECIAL_RANGE).map_err(short)?,
                special_in_air: file.f32(SPECIAL_RANGE_IN_AIR).map_err(short)?,
                special_in_boost: file.f32(SPECIAL_RANGE_IN_BOOST).map_err(short)?,
            },
            aim_turn_rate: f32::from(file.i16(AIM_TURN_RATE).map_err(short)?) * DEGREES_PER_UNIT,
            strike_turn_rate: f32::from(file.i16(STRIKE_TURN_RATE).map_err(short)?) * DEGREES_PER_UNIT,
            helps_allies: file.u8(HELPS_ALLIES).map_err(short)? != 0,
            return_distance: file.u8(RETURN_DISTANCE).map_err(short)?.into(),
            build: executable.u8(body.offset(BODY_BUILD))?,
            head: [
                read_head(file, HEAD_YAW).map_err(short)?,
                read_head(file, HEAD_PITCH).map_err(short)?,
            ],
            stance: executable.u8(body.offset(BODY_STANCE))?,
            is_mute: file.u8(IS_MUTE).map_err(short)? != 0,
            sheet: BorgSheet {
                height: executable.f32(body.offset(BODY_HIP_HEIGHT))?,
                ..read_sheet(file).map_err(short)?
            },
        })
    }
}

/// How the head turns one way or the other, the angles of its two sides being at some places in the lists.
fn read_head(file: ByteView<'_>, sides: [usize; 2]) -> Result<HeadSweep, OutOfBounds> {
    let angles = |list: usize| {
        let [first, second] = sides.map(|side| file.i16(list + side));
        Ok([first?, second?].map(|angle| f32::from(angle) * DEGREES_PER_UNIT))
    };
    Ok(HeadSweep {
        seen: angles(HEAD_SEEN)?,
        turned: angles(HEAD_TURNED)?,
    })
}

fn read_sheet(file: ByteView<'_>) -> Result<BorgSheet, OutOfBounds> {
    let marks = |first, count| {
        (first..first + count)
            .map(|at| file.i8(at).map(i32::from))
            .collect::<Result<_, _>>()
    };
    let is_free = file.i8(SHEET_FREE_FLIGHT)? != 0;
    Ok(BorgSheet {
        style: file.i8(SHEET_STYLE)?.into(),
        flight: if is_free {
            FREE_FLIGHT
        } else {
            file.i8(SHEET_FLIGHT)?.into()
        },
        jump: file.i8(SHEET_JUMP)?.into(),
        strengths: marks(SHEET_STRENGTHS, SHEET_STRENGTH_COUNT)?,
        attacks: marks(SHEET_ATTACKS, SHEET_ATTACK_COUNT)?,
        ..BorgSheet::default()
    })
}

/// What the table of the body says about movement.
struct BodyTraits {
    turn_ticks: [u32; 5],
    slides: bool,
    step_slides: bool,
    faces_ahead: bool,
    restarts_at_once: bool,
    changes_foot: bool,
    stops_on_either_foot: bool,
    has_engine: bool,
    raises_dust: bool,
}

impl BodyTraits {
    fn read(executable: &DolExecutable, body: Address) -> Result<Self, DolExecutableError> {
        Ok(Self {
            turn_ticks: turn_ticks(executable, body)?,
            slides: executable.u32(body.offset(BODY_FLAGS))? & SLIDES_FLAG != 0,
            step_slides: executable.u32(body.offset(BODY_FLAGS))? & SLIDING_STEP_FLAG != 0,
            faces_ahead: executable.u32(body.offset(BODY_FLAGS))? & FACES_AHEAD_FLAG != 0,
            restarts_at_once: executable.u8(body.offset(BODY_STANCE))? != STOPPING_STANCE,
            changes_foot: executable.u8(body.offset(BODY_STANCE))? == STEPPING_STANCE,
            stops_on_either_foot: executable.u32(body.offset(BODY_FLAGS))? & ONE_STOP_FLAG == 0,
            has_engine: executable.u8(body.offset(BODY_ENGINE))? != NO_ENGINE,
            raises_dust: executable.u32(body.offset(BODY_FLAGS))? & DUST_FLAG != 0,
        })
    }
}

fn angle(executable: &DolExecutable, address: Address) -> Result<f32, DolExecutableError> {
    Ok(f32::from(executable.i16(address)?) * DEGREES_PER_UNIT)
}

fn turn_ticks(executable: &DolExecutable, body: Address) -> Result<[u32; 5], DolExecutableError> {
    let mut ticks = [0; 5];
    for (address, ticks) in (0..)
        .map(|index| body.offset(BODY_TURN_TICKS + index * HALFWORD_SIZE))
        .zip(&mut ticks)
    {
        *ticks = u32::from(executable.u16(address)?);
    }
    Ok(ticks)
}

fn read_movement(file: ByteView, body: BodyTraits) -> Result<MovementDefinition, OutOfBounds> {
    let mut speeds = [0.0; 5];
    for (index, speed) in speeds.iter_mut().enumerate() {
        *speed = file.f32(WALK_SPEEDS + index * WORD_SIZE)?;
    }
    Ok(MovementDefinition {
        walk: Walk {
            speeds,
            turn_ticks: body.turn_ticks,
        },
        run: Run {
            speed: file.f32(RUN_SPEED)?,
            turn_rate: file.f32(RUN_TURN_RATE)?,
            slides: body.slides,
            restarts_at_once: body.restarts_at_once,
            changes_foot: body.changes_foot,
            stops_on_either_foot: body.stops_on_either_foot,
        },
        jump: Jump {
            speed: file.f32(JUMP_SPEED)?,
            forward_speed: file.f32(JUMP_FORWARD_SPEED)?,
            short_ticks: file.u8(JUMP_SHORT_TICKS)?.into(),
            held_ticks: file.u8(JUMP_HELD_TICKS)?.into(),
            rest_ticks: file.u8(JUMP_REST_TICKS)?.into(),
            air_control: file.f32(AIR_CONTROL)?,
        },
        air_jump: AirJump {
            maximum: file.u8(AIR_JUMP_MAXIMUM)?.into(),
            speed: file.f32(AIR_JUMP_SPEED)?,
            ticks: u32::from(file.u8(AIR_JUMP_TICKS)?) + AIR_JUMP_FIRST_TICK,
            rest_ticks: file.u8(AIR_JUMP_REST_TICKS)?.into(),
        },
        jetpack: Jetpack {
            thrust: file.f32(JETPACK_THRUST)?,
            angle: f32::from(file.i16(JETPACK_ANGLE)?) * DEGREES_PER_UNIT,
            turn_rate: file.f32(JETPACK_TURN_RATE)?,
        },
        dash: Dash {
            forward: read_dash_step(file, DASH_FORWARD)?,
            side: read_dash_step(file, DASH_SIDE)?,
            back: read_dash_step(file, DASH_BACK)?,
            circling: Circling {
                near_distance: file.f32(CIRCLING_NEAR_DISTANCE)?,
                far_distance: file.f32(CIRCLING_FAR_DISTANCE)?,
                angle: file.f32(CIRCLING_ANGLE)?,
                far_angle: file.f32(CIRCLING_FAR_ANGLE)?,
            },
            faces_ahead: body.faces_ahead,
            slides: body.step_slides,
            can_jump: body.has_engine,
        },
        boost: Boost {
            speed: file.f32(BOOST_SPEED)?,
            acceleration: file.f32(BOOST_ACCELERATION)?,
            vertical_speed: file.f32(BOOST_VERTICAL_SPEED)?,
            gravity: file.f32(BOOST_GRAVITY)?,
            ticks: file.f32(BOOST_TICKS)?,
            turn_rate: file.f32(BOOST_TURN_RATE)?,
            until_empty: body.has_engine,
        },
        gravity: Gravity {
            rising: file.f32(RISING_GRAVITY)?,
            falling: file.f32(FALLING_GRAVITY)?,
            terminal_speed: file.f32(TERMINAL_SPEED)?,
        },
        limits: SpeedLimits {
            speed: file.f32(SPEED_LIMIT)?,
            rise: file.f32(RISE_LIMIT)?,
        },
        gauge: Gauge {
            maximum: file.i16(GAUGE_MAXIMUM)?.into(),
            refill_delay: file.i16(GAUGE_REFILL_DELAY)?.into(),
            refill: file.i16(GAUGE_REFILL)?.into(),
            jetpack_start_cost: file.i16(GAUGE_JETPACK_START_COST)?.into(),
            jetpack_tick_cost: file.i16(GAUGE_JETPACK_TICK_COST)?.into(),
            boost_start_cost: file.i16(GAUGE_BOOST_START_COST)?.into(),
            boost_tick_cost: file.i16(GAUGE_BOOST_TICK_COST)?.into(),
            refills_in_air: false,
        },
        is_on_jets: file.u8(IS_ON_JETS)? != 0,
        raises_dust: body.raises_dust,
    })
}

fn read_dash_step(file: ByteView, start: usize) -> Result<DashStep, OutOfBounds> {
    Ok(DashStep {
        speed: file.f32(start)?,
        acceleration: file.f32(start + DASH_ACCELERATION)?,
        minimum_speed: file.f32(start + DASH_MINIMUM_SPEED)?,
        hold_ticks: file.f32(start + DASH_HOLD_TICKS)?,
    })
}

fn read_second_view(file: ByteView) -> Result<RoleView, OutOfBounds> {
    Ok(RoleView {
        height: file.f32(SECOND_CAMERA_HEIGHT)?,
        minimum_distance: file.f32(SECOND_CAMERA_MINIMUM_DISTANCE)?,
        maximum_distance: file.f32(SECOND_CAMERA_MAXIMUM_DISTANCE)?,
    })
}

fn read_camera(file: ByteView) -> Result<BorgCamera, OutOfBounds> {
    let rise = |start| {
        file.f32(start)
            .map(|height| libm::atan2f(height, TARGET_PLANE).to_degrees())
    };
    let side = |start| file.i16(start).map(|units| f32::from(units) * DEGREES_PER_UNIT);
    let [first, second] = END_VIEW_SIDES;
    Ok(BorgCamera {
        height: file.f32(CAMERA_HEIGHT)?,
        minimum_distance: file.f32(CAMERA_MINIMUM_DISTANCE)?,
        maximum_distance: file.f32(CAMERA_MAXIMUM_DISTANCE)?,
        lowest_target: rise(CAMERA_LOWEST_TARGET)?,
        highest_target: rise(CAMERA_HIGHEST_TARGET)?,
        end: EndView {
            height: file.f32(END_VIEW_HEIGHT)?,
            start_distance: file.f32(END_VIEW_START_DISTANCE)?,
            end_distance: file.f32(END_VIEW_END_DISTANCE)?,
            sides: [side(first)?, side(second)?],
        },
    })
}
