use capsule_disc::bytes::{ByteView, OutOfBounds};

use super::borg_statistics::DEGREES_PER_UNIT;
use super::strike::{ConditionBinding, ConditionReceiver, StrikeFlags};
use super::unit_sounds::StrikeSounds;
use crate::definition::borg::combat::{PushOrigin, ReactionDefinition, ShotChange, StrikeDefinition};
use crate::definition::rumble::StrikeRumble;

const RECORD_SIZE: usize = 0x18;
const DAMAGE: usize = 0x00;
const STAGGER: usize = 0x02;
const IMBALANCE: usize = 0x04;
/// Level of what the strikes that do not count in a combo give.
const LEVEL: usize = 0x05;
const COMBO: usize = 0x05;
const HEALTH_CURVE: usize = 0x06;
const ENERGY_CURVE: usize = 0x07;
const FREEZE_TICKS: usize = 0x08;
const SPARK: usize = 0x09;
const SOUND: usize = 0x0a;
const REACTION: usize = 0x0b;
const PUSH: usize = 0x0d;
const PUSH_ORIGIN: usize = 0x0e;
const FLAGS: usize = 0x10;
const OTHER_FLAGS: usize = 0x12;
const PUSH_TURN: usize = 0x14;
const PUSH_RISE: usize = 0x15;
const REPEAT_TICKS: usize = 0x16;

/// Angles stored in a byte count in 256ths of a turn.
const BYTE_ANGLE: f32 = 256.0 * DEGREES_PER_UNIT;

const KNOCKS_DOWN: u8 = 0x02;
const IS_HIGH: u8 = 0x04;
const IS_LOW: u8 = 0x08;
const IS_STRAIGHT: u8 = 0x10;
const IS_SIDEWAYS: u8 = 0x20;
const IS_SPECIAL: u8 = 0x40;
const IS_FORCED: u8 = 0x80;

const PIERCES: u16 = 0x01;
const HEALS: u16 = 0x02;
const IS_INCIDENTAL: u16 = 0x20;
const REACHES_OWNER: u16 = 0x40;
const SPARES_ALLIES: u16 = 0x80;
const IS_RUTHLESS: u16 = 0x1000;
/// Flags of the strikes that heal, change the size, swap the places or turn the victim into another borg.
const IS_FELT_LITTLE: u16 = 0x021e;
/// One of the other flags.
const IS_FELT_STRONGLY: u16 = 0x01;
/// One of the other flags, which turns the victim into another borg.
const TRANSFORMS: u16 = 0x1000;
/// One of the other flags.
const IGNORES_COMBO: u16 = 0x4000;
/// The other flags of the strikes that neither stop their victim nor make it flash.
const IS_UNFELT: u16 = 0x0fc0;
/// One of the other flags.
const REACHES_BURSTING_ALLIES: u16 = 0x10;
/// One of the other flags.
const REACHES_DECOR: u16 = 0x8000;
/// The other flags that change the shots that go through something.
const SHOT_CHANGES: [(u16, ShotChange); 4] = [
    (0x40, ShotChange::Faster),
    (0x80, ShotChange::Slower),
    (0x100, ShotChange::Larger),
    (0x200, ShotChange::Smaller),
];

const FROM_MOVEMENT: i8 = 0;
const FROM_VOLUME: i8 = 2;
const FROM_CENTRES: i8 = 3;
const FROM_FACING: i8 = 4;

/// Reads what the hits of the borgs do.
#[derive(Clone, Copy)]
pub(super) struct StrikeReader<'a> {
    pub(super) sounds: &'a StrikeSounds,
    /// What the flags give to what the strikes hit.
    pub(super) conditions: &'a [ConditionBinding],
}

impl StrikeReader<'_> {
    /// Reads a record of the table of the strikes of a borg.
    pub(super) fn read(self, table: ByteView, index: u16) -> Result<StrikeDefinition, OutOfBounds> {
        let start = usize::from(index) * RECORD_SIZE;
        let reaction = table.u8(start + REACTION)?;
        let flags = table.u16(start + FLAGS)?;
        let other_flags = table.u16(start + OTHER_FLAGS)?;
        let level = table.u8(start + LEVEL)?;
        let words = StrikeFlags {
            first: flags,
            second: other_flags,
        };
        let conditions = self
            .conditions
            .iter()
            .filter(|binding| words.has(binding.word, binding.flag));
        let received_by = |receiver: ConditionReceiver| {
            let received = conditions.clone().filter(|binding| binding.to == receiver);
            received
                .map(|binding| {
                    let scale = if binding.is_scaled { i32::from(level) } else { 1 };
                    (binding.gives.clone(), binding.level * scale)
                })
                .collect()
        };
        let has = |flag: u8| reaction & flag != 0;
        Ok(StrikeDefinition {
            damage: table.u16(start + DAMAGE)?.into(),
            stagger: table.u16(start + STAGGER)?.into(),
            imbalance: table.u8(start + IMBALANCE)?.into(),
            combo: table.u8(start + COMBO)?.into(),
            freeze_ticks: table.u8(start + FREEZE_TICKS)?.into(),
            is_unfelt: other_flags & IS_UNFELT != 0,
            is_incidental: flags & IS_INCIDENTAL != 0,
            reaction: ReactionDefinition {
                knocks_down: has(KNOCKS_DOWN),
                is_low: has(IS_LOW),
                is_high: has(IS_HIGH),
                is_sideways: has(IS_SIDEWAYS),
                is_straight: has(IS_STRAIGHT),
                is_special: has(IS_SPECIAL),
                is_forced: has(IS_FORCED),
            },
            push: table.i8(start + PUSH)?.unsigned_abs().into(),
            push_origin: match table.i8(start + PUSH_ORIGIN)? {
                FROM_MOVEMENT => PushOrigin::Movement,
                FROM_VOLUME => PushOrigin::Volume,
                FROM_CENTRES => PushOrigin::Centres,
                FROM_FACING => PushOrigin::Facing,
                _ => PushOrigin::Attacker,
            },
            push_turn: -f32::from(table.i8(start + PUSH_TURN)?) * BYTE_ANGLE,
            push_rise: f32::from(table.i8(start + PUSH_RISE)?) * BYTE_ANGLE,
            repeat_ticks: u32::try_from(table.i8(start + REPEAT_TICKS)?)
                .ok()
                .filter(|&ticks| ticks > 0),
            pierces: flags & PIERCES != 0,
            spares_allies: flags & SPARES_ALLIES != 0,
            reaches_owner: flags & REACHES_OWNER != 0,
            reaches_bursting_allies: other_flags & REACHES_BURSTING_ALLIES != 0,
            reaches_decor: other_flags & REACHES_DECOR != 0,
            heals: flags & HEALS != 0,
            alters_shots: SHOT_CHANGES
                .into_iter()
                .filter(|(flag, _)| other_flags & flag != 0)
                .map(|(_, change)| change)
                .collect(),
            // A number below zero makes no spark.
            spark: usize::try_from(table.i8(start + SPARK)?).ok(),
            sounds: self.sounds.of_kind(table.u8(start + SOUND)?),
            rumble: if other_flags & IS_FELT_STRONGLY != 0 {
                StrikeRumble::Strong
            } else if flags & IS_FELT_LITTLE != 0 || other_flags & TRANSFORMS != 0 {
                StrikeRumble::Light
            } else {
                StrikeRumble::Usual
            },
            is_ruthless: flags & IS_RUTHLESS != 0,
            ignores_combo: other_flags & IGNORES_COMBO != 0,
            health_curve: table.u8(start + HEALTH_CURVE)?.into(),
            energy_curve: table.u8(start + ENERGY_CURVE)?.into(),
            gives: received_by(ConditionReceiver::Struck),
            earns: received_by(ConditionReceiver::Striker),
            only_touches: conditions.into_iter().any(|binding| binding.only_touches),
        })
    }
}
