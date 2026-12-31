use super::OperandKind;
use crate::definition::common::{DefinitionId, InvalidDefinitionId};

/// Name of a borg, by its number on the disc.
pub(super) fn borg_id(number: u16) -> Result<DefinitionId, InvalidDefinitionId> {
    format!("pl{number:04x}").parse()
}

/// Name of a commander, by its number on the disc.
pub(in crate::import) fn commander_id(number: u32) -> Result<DefinitionId, InvalidDefinitionId> {
    format!("commander_{number:02}").parse()
}

/// Name of a group of borgs, by its number on the disc.
pub(super) fn group_id(number: u32) -> Result<DefinitionId, InvalidDefinitionId> {
    format!("group_{number:02}").parse()
}

/// Name of a stage, by its number on the disc.
pub(super) fn stage_id(number: u8) -> Result<DefinitionId, InvalidDefinitionId> {
    format!("st{number:02x}").parse()
}

/// Name of a mission, by its number on the disc.
pub(super) fn mission_id(number: u32) -> Result<DefinitionId, InvalidDefinitionId> {
    format!("mission_{number:03}").parse()
}

/// Name of a scene, by its number on the disc.
pub(super) fn event_id(number: u32) -> Result<DefinitionId, InvalidDefinitionId> {
    format!("event_{number:02}").parse()
}

/// Name of what an operand refers to.
pub(super) fn operand_id(kind: OperandKind, number: u16) -> Result<DefinitionId, InvalidDefinitionId> {
    match kind {
        OperandKind::Mission => mission_id(number.into()),
        OperandKind::Event => event_id(number.into()),
        OperandKind::Borg => borg_id(number),
        OperandKind::Commander => commander_id(number.into()),
    }
}
