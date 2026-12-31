use std::collections::BTreeMap;

use capsule_disc::executable::{Address, DolExecutable};

use super::{ChainBinding, ChainError, ChainKind, GuardBinding};
use crate::definition::borg::chain::{ChainDefinition, ChainGuardDefinition, ChainLinkDefinition};
use crate::definition::borg::combat::JointAxis;

const LINK_SIZE: u32 = 0x30;
const LINK_CENTRE: u32 = 0x00;
const LINK_PUSH: u32 = 0x0c;
const LINK_SIDE: u32 = 0x18;
const LINK_REACH: u32 = 0x24;
const LINK_LENGTH: u32 = 0x28;
const LINK_JOINT: u32 = 0x2c;
const LINK_HOLDER: u32 = 0x2d;
const LINK_AXIS: u32 = 0x2e;
const LINK_SIGN: u32 = 0x2f;

/// Numbers of the axes that joints go along.
const UPRIGHT_AXIS: u8 = 1;
const AHEAD_AXIS: u8 = 2;

/// A list of guards: their number, their joints and their shapes.
const LIST_SIZE: u32 = 0x0c;
const LIST_JOINTS: u32 = 0x04;
const LIST_SHAPES: u32 = 0x08;
const BALL_SIZE: u32 = 0x10;
const BALL_RADIUS: u32 = 0x0c;
const WALL_SIZE: u32 = 0x0c;

/// Reads the joints of a borg that hang and swing.
pub(in crate::import) struct ChainReader<'a> {
    pub(in crate::import) executable: &'a DolExecutable,
    /// Where each table is.
    pub(in crate::import) tables: &'a BTreeMap<String, Address>,
    pub(in crate::import) kinds: &'a BTreeMap<String, ChainKind>,
}

impl ChainReader<'_> {
    pub(in crate::import) fn read(
        &self,
        chains: &BTreeMap<String, ChainBinding>,
    ) -> Result<BTreeMap<String, ChainDefinition>, ChainError> {
        let chains = chains.iter();
        chains
            .map(|(name, binding)| Ok((name.clone(), self.chain(binding)?)))
            .collect()
    }

    fn chain(&self, binding: &ChainBinding) -> Result<ChainDefinition, ChainError> {
        let kind = self.kinds.get(&binding.kind);
        let kind = kind.ok_or_else(|| ChainError::UnknownKind {
            kind: binding.kind.clone(),
        })?;
        let table = self.table(&binding.table)?;
        let links = binding.first..binding.first + binding.joints;
        let links = links.map(|index| self.link(table.offset(index * LINK_SIZE)));
        let mut guards = Vec::new();
        if let Some(balls) = &binding.balls {
            guards.extend(self.guards(balls, |joint, index, shapes| {
                let ball = shapes.offset(index * BALL_SIZE);
                Ok(ChainGuardDefinition::Ball {
                    joint,
                    centre: self.executable.vector3(ball)?,
                    radius: self.executable.f32(ball.offset(BALL_RADIUS))?,
                })
            })?);
        }
        if let Some(walls) = &binding.walls {
            guards.extend(self.guards(walls, |joint, index, shapes| {
                Ok(ChainGuardDefinition::Wall {
                    joint,
                    facing: self.executable.vector3(shapes.offset(index * WALL_SIZE))?,
                })
            })?);
        }
        Ok(ChainDefinition {
            links: links.collect::<Result<_, _>>()?,
            follow_share: kind.follow_share,
            rising_share: kind.rising_share,
            clearance: binding.clearance,
            guards,
        })
    }

    fn table(&self, name: &str) -> Result<Address, ChainError> {
        let table = self.tables.get(name).copied();
        table.ok_or_else(|| ChainError::MissingTable {
            table: name.to_owned(),
        })
    }

    fn link(&self, link: Address) -> Result<ChainLinkDefinition, ChainError> {
        let executable = self.executable;
        let joint = executable.u8(link.offset(LINK_JOINT))?.into();
        let is_reversed = executable.i8(link.offset(LINK_SIGN))? < 0;
        let along = match (executable.u8(link.offset(LINK_AXIS))?, is_reversed) {
            (UPRIGHT_AXIS, false) => JointAxis::Y,
            (UPRIGHT_AXIS, true) => JointAxis::MinusY,
            (AHEAD_AXIS, false) => JointAxis::Z,
            (AHEAD_AXIS, true) => JointAxis::MinusZ,
            (axis, _) => return Err(ChainError::UnknownAxis { joint, axis }),
        };
        Ok(ChainLinkDefinition {
            joint,
            holder: executable.u8(link.offset(LINK_HOLDER))?.into(),
            length: executable.f32(link.offset(LINK_LENGTH))?,
            centre: executable.vector3(link.offset(LINK_CENTRE))?,
            reach: executable.f32(link.offset(LINK_REACH))?,
            push: executable.vector3(link.offset(LINK_PUSH))?,
            side: executable.vector3(link.offset(LINK_SIDE))?,
            along,
        })
    }

    /// Reads a list of guards, given how one is read from its joint, its position and the shapes of the list.
    fn guards(
        &self,
        binding: &GuardBinding,
        read: impl Fn(usize, u32, Address) -> Result<ChainGuardDefinition, ChainError>,
    ) -> Result<Vec<ChainGuardDefinition>, ChainError> {
        let list = self.table(&binding.table)?.offset(binding.record * LIST_SIZE);
        let count = self.executable.u32(list)?;
        let joints = self.executable.pointer(list.offset(LIST_JOINTS))?;
        let shapes = self.executable.pointer(list.offset(LIST_SHAPES))?;
        let Some((joints, shapes)) = joints.zip(shapes) else {
            return Ok(Vec::new());
        };
        (0..count)
            .map(|index| read(self.executable.u8(joints.offset(index))?.into(), index, shapes))
            .collect()
    }
}
