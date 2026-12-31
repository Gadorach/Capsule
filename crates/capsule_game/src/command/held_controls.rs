use std::num::ParseIntError;
use std::str::FromStr;

use thiserror::Error;

use capsule_screen::input::{PORT_COUNT, ScreenButton, UnknownButton};

use crate::input::ControlPorts;

const TICKS_SEPARATOR: char = ':';
const CONTROL_SEPARATOR: char = ',';
const PLAYER_SEPARATOR: char = '.';
/// Tilt of the stick that moves a unit without any quick move.
const SLOW_TILT: f32 = 0.6;

/// Controls held for some ticks, written as `30` or `30:ahead,jump`, or as `30:ahead,2.jump` for the second player.
///
/// The stick is pushed at once, which starts the quick moves, unless `slowly` follows its directions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeldControls {
    /// Number of ticks.
    pub ticks: u32,
    /// What is held by each player, the first one always having a controller.
    pub ports: ControlPorts,
}

/// The text does not say what is held.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum InvalidHeldControls {
    /// The number of ticks is not a number.
    #[error("`{text}` is not a number of ticks")]
    Ticks {
        /// The rejected text.
        text: String,
        /// The failure.
        #[source]
        source: ParseIntError,
    },
    /// The player does not exist.
    #[error("`{text}` is not a player, from 1 to {PORT_COUNT}")]
    Player {
        /// The rejected text.
        text: String,
    },
    /// The control does not exist.
    #[error(
        "`{text}` is not one of: ahead, back, left, right, slowly, jump, attack, special, burst, next_target, previous_target, ally_target, exchange, next_reserve, previous_reserve, nor a button of the screens"
    )]
    Control {
        /// The rejected text.
        text: String,
        /// The failure.
        #[source]
        source: UnknownButton,
    },
}

impl FromStr for HeldControls {
    type Err = InvalidHeldControls;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (ticks, controls) = text.split_once(TICKS_SEPARATOR).unwrap_or((text, ""));
        let mut held = Self {
            ticks: ticks.parse().map_err(|source| InvalidHeldControls::Ticks {
                text: ticks.to_owned(),
                source,
            })?,
            ports: ControlPorts::default(),
        };
        held.ports.plug(0);
        for control in controls.split(CONTROL_SEPARATOR).filter(|text| !text.is_empty()) {
            let (player, control) = control.split_once(PLAYER_SEPARATOR).unwrap_or(("1", control));
            let port = player
                .parse()
                .ok()
                .and_then(|player: usize| player.checked_sub(1));
            let state = port.and_then(|port| held.ports.plug(port));
            let state = state.ok_or_else(|| InvalidHeldControls::Player {
                text: player.to_owned(),
            })?;
            match control {
                "ahead" => state.stick.y += 1.0,
                "back" => state.stick.y -= 1.0,
                "left" => state.stick.x -= 1.0,
                "right" => state.stick.x += 1.0,
                "slowly" => state.stick *= SLOW_TILT,
                "jump" => state.jump = true,
                "attack" => state.attack = true,
                "special" => state.special = true,
                "burst" => state.burst = true,
                "next_target" => state.next_target = true,
                "previous_target" => state.previous_target = true,
                "ally_target" => state.ally_target = true,
                "exchange" => state.exchange = true,
                "next_reserve" => state.next_reserve = true,
                "previous_reserve" => state.previous_reserve = true,
                _ => {
                    let button: Result<ScreenButton, _> = control.parse();
                    let button = button.map_err(|source| InvalidHeldControls::Control {
                        text: control.to_owned(),
                        source,
                    })?;
                    state.buttons.extend([button]);
                }
            }
            state.stick = state.stick.clamp_length_max(1.0);
        }
        Ok(held)
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;

    #[test]
    fn controls_follow_the_number_of_ticks() {
        let held: HeldControls = "30:ahead,jump".parse().expect("valid controls");
        assert_eq!((held.ticks, held.ports.port(0).stick), (30, Vec2::Y));
        assert!(held.ports.port(0).jump);
        let held: HeldControls = "30:ahead,slowly".parse().expect("valid controls");
        assert_eq!(held.ports.port(0).stick, Vec2::Y * SLOW_TILT);
        assert_eq!("12".parse::<HeldControls>().map(|held| held.ticks), Ok(12));
    }

    #[test]
    fn a_number_gives_a_control_to_another_player() {
        let held: HeldControls = "30:ahead,2.jump".parse().expect("valid controls");
        assert!(held.ports.port(1).jump && !held.ports.port(0).jump);
        assert!(
            format!("30:{}.jump", PORT_COUNT + 1)
                .parse::<HeldControls>()
                .is_err()
        );
        assert!("30:0.jump".parse::<HeldControls>().is_err());
    }

    #[test]
    fn unknown_controls_are_refused() {
        assert!("30:fly".parse::<HeldControls>().is_err());
        assert!("ahead".parse::<HeldControls>().is_err());
    }
}
