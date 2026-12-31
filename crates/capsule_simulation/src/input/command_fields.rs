use capsule_script::convert::{number, truth};
use glam::Vec2;

use super::UnitCommand;
use crate::angle::Heading;
use crate::script::ScriptField;

/// Everything the minds can read in the controls of a unit, and change.
pub(crate) const COMMAND_FIELDS: &[ScriptField<UnitCommand>] = &[
    ScriptField {
        name: "heading",
        read: |command| command.view.degrees().into(),
        write: Some(|command, value| number(&value).map(|value| command.view = Heading::from_degrees(value))),
    },
    ScriptField {
        name: "moves",
        read: |command| (command.stick != Vec2::ZERO).into(),
        write: Some(|command, value| {
            truth(&value).map(|moves| command.stick = if moves { Vec2::Y } else { Vec2::ZERO })
        }),
    },
    ScriptField {
        name: "side",
        read: |command| (-command.stick.x).into(),
        write: Some(|command, value| number(&value).map(|value| command.stick.x = -value)),
    },
    ScriptField {
        name: "ahead",
        read: |command| command.stick.y.into(),
        write: Some(|command, value| number(&value).map(|value| command.stick.y = value)),
    },
    ScriptField {
        name: "jump",
        read: |command| command.jump.into(),
        write: Some(|command, value| truth(&value).map(|value| command.jump = value)),
    },
    ScriptField {
        name: "attack",
        read: |command| command.attack.into(),
        write: Some(|command, value| truth(&value).map(|value| command.attack = value)),
    },
    ScriptField {
        name: "special",
        read: |command| command.special.into(),
        write: Some(|command, value| truth(&value).map(|value| command.special = value)),
    },
    ScriptField {
        name: "burst",
        read: |command| command.burst.into(),
        write: Some(|command, value| truth(&value).map(|value| command.burst = value)),
    },
    ScriptField {
        name: "next_target",
        read: |command| command.next_target.into(),
        write: Some(|command, value| truth(&value).map(|value| command.next_target = value)),
    },
    ScriptField {
        name: "previous_target",
        read: |command| command.previous_target.into(),
        write: Some(|command, value| truth(&value).map(|value| command.previous_target = value)),
    },
    ScriptField {
        name: "ally_target",
        read: |command| command.ally_target.into(),
        write: Some(|command, value| truth(&value).map(|value| command.ally_target = value)),
    },
    ScriptField {
        name: "exchange",
        read: |command| command.exchange.into(),
        write: Some(|command, value| truth(&value).map(|value| command.exchange = value)),
    },
    ScriptField {
        name: "next_reserve",
        read: |command| command.next_reserve.into(),
        write: Some(|command, value| truth(&value).map(|value| command.next_reserve = value)),
    },
    ScriptField {
        name: "previous_reserve",
        read: |command| command.previous_reserve.into(),
        write: Some(|command, value| truth(&value).map(|value| command.previous_reserve = value)),
    },
];
