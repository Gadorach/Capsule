use std::collections::BTreeMap;

use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use crate::definition::borg::tactics::{
    AttackAim, AttackKind, AttackOdds, AttackPress, AttackTactics, BorgTactics,
};

const REACH_SIZE: u32 = 4;

const BODY_FORM: u32 = 0x01;
const BODY_KINDS: u32 = 0xb8;
const BODY_SHOT_ODDS: OddsTables = OddsTables {
    still: 0xca,
    moving: 0xd0,
    in_air: 0xd6,
};
const BODY_STRIKE_ODDS: OddsTables = OddsTables {
    still: 0xdc,
    moving: 0xe2,
    in_air: 0xe8,
};
const BODY_REACHES: u32 = 0xf0;
const BODY_AIMS: u32 = 0x108;
const BODY_PRESSES: u32 = 0x10e;
const BODY_DISTANCE: u32 = 0x114;

const STRIKE: u8 = 0;
const SHOT: u8 = 1;

/// Places of the chances of the attacks in the table of a borg.
#[derive(Debug, Clone, Copy)]
struct OddsTables {
    still: u32,
    moving: u32,
    in_air: u32,
}

/// What the machine knows about a borg.
pub(in crate::import) struct TacticsTable<'a> {
    pub(in crate::import) executable: &'a DolExecutable,
    /// Table of the borg.
    pub(in crate::import) body: Address,
}

impl TacticsTable<'_> {
    /// The tactics, `slots` giving the places of the attacks in the tables.
    pub(in crate::import) fn read(
        &self,
        slots: &BTreeMap<String, u32>,
    ) -> Result<BorgTactics, DolExecutableError> {
        let mut attacks = BTreeMap::new();
        for (name, &slot) in slots {
            if let Some(attack) = self.attack(slot)? {
                attacks.insert(name.clone(), attack);
            }
        }
        Ok(BorgTactics {
            form: self.byte(BODY_FORM)?.into(),
            distance: self.executable.f32(self.body.offset(BODY_DISTANCE))?,
            attacks,
        })
    }

    /// The attack of a slot, if there is one.
    fn attack(&self, slot: u32) -> Result<Option<AttackTactics>, DolExecutableError> {
        let (kind, odds) = match self.byte(BODY_KINDS + slot)? {
            STRIKE => (AttackKind::Strike, BODY_STRIKE_ODDS),
            SHOT => (AttackKind::Shot, BODY_SHOT_ODDS),
            _ => return Ok(None),
        };
        let reach = self.body.offset(BODY_REACHES + slot * REACH_SIZE);
        Ok(Some(AttackTactics {
            kind,
            aim: aim(self.byte(BODY_AIMS + slot)?),
            press: press(self.byte(BODY_PRESSES + slot)?),
            reach: self.executable.f32(reach)?,
            odds: AttackOdds {
                still: self.byte(odds.still + slot)?.into(),
                moving: self.byte(odds.moving + slot)?.into(),
                in_air: self.byte(odds.in_air + slot)?.into(),
            },
        }))
    }

    fn byte(&self, place: u32) -> Result<u8, DolExecutableError> {
        self.executable.u8(self.body.offset(place))
    }
}

const fn aim(number: u8) -> AttackAim {
    match number {
        1 => AttackAim::HurtAlly,
        2 => AttackAim::Ally,
        _ => AttackAim::Enemy,
    }
}

const fn press(number: u8) -> AttackPress {
    match number {
        1 => AttackPress::Repeated,
        2 => AttackPress::Charged,
        3 => AttackPress::ChargedAtOnce,
        _ => AttackPress::Once,
    }
}
