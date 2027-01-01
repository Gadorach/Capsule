use capsule_network::exchange::{InputFrame, InputFrameError};
use capsule_screen::input::ScreenButton;
use capsule_simulation::input::{UnitCommand, WrittenTick};
use thiserror::Error;

use crate::battle::ViewAim;
use crate::input::ControlState;

const _: () = assert!(
    ScreenButton::NAMES.len() <= u32::BITS as usize,
    "each button needs its bit"
);

/// What the player of a computer gives for a tick.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PlayerTick {
    /// What the player asks for.
    pub state: ControlState,
    /// What the view of the player changes in it.
    pub aim: ViewAim,
}

/// What a player gives for a tick cannot be written.
#[derive(Debug, Error)]
pub enum PlayerTickError {
    /// It cannot be turned into bytes.
    #[error("cannot write what a player does")]
    Unwritable(#[from] postcard::Error),
    /// It takes too much room.
    #[error("what a player does cannot be given")]
    TooLong(#[from] InputFrameError),
}

impl PlayerTick {
    /// Writes it for the other computers.
    ///
    /// # Errors
    /// Fails when it takes too much room.
    pub fn write(&self) -> Result<InputFrame, PlayerTickError> {
        let ControlState {
            stick,
            jump,
            attack,
            special,
            burst,
            next_target,
            previous_target,
            ally_target,
            exchange,
            next_reserve,
            previous_reserve,
            buttons,
        } = self.state;
        let command = UnitCommand {
            stick,
            view: self.aim.heading,
            jump,
            attack,
            special,
            burst,
            next_target,
            previous_target,
            ally_target,
            exchange,
            next_reserve,
            previous_reserve,
            keeps_target: self.aim.keeps_target,
        };
        let down = ScreenButton::NAMES.map(|(_, button)| buttons.contains(button));
        let written = WrittenTick::new(command, bits(&down).fold(0, |bits, place| bits | 1 << place));
        Ok(postcard::to_allocvec(&written)?.try_into()?)
    }

    /// Reads what a computer has written, which is nothing at all when it has no meaning.
    pub fn read(frame: &InputFrame) -> Self {
        let written = postcard::from_bytes::<WrittenTick>(frame.as_bytes());
        written.map(Self::from).unwrap_or_default()
    }
}

impl From<WrittenTick> for PlayerTick {
    fn from(written: WrittenTick) -> Self {
        let UnitCommand {
            stick,
            view: heading,
            jump,
            attack,
            special,
            burst,
            next_target,
            previous_target,
            ally_target,
            exchange,
            next_reserve,
            previous_reserve,
            keeps_target,
        } = written.command();
        let buttons = ScreenButton::NAMES.into_iter().enumerate();
        let down = buttons.filter(|(place, _)| written.buttons >> place & 1 != 0);
        Self {
            state: ControlState {
                stick,
                jump,
                attack,
                special,
                burst,
                next_target,
                previous_target,
                ally_target,
                exchange,
                next_reserve,
                previous_reserve,
                buttons: down.map(|(_, (_, button))| button).collect(),
            },
            aim: ViewAim {
                heading,
                keeps_target,
            },
        }
    }
}

/// The places of those that are true.
fn bits(list: &[bool]) -> impl Iterator<Item = usize> {
    list.iter()
        .enumerate()
        .filter_map(|(place, is_set)| is_set.then_some(place))
}

#[cfg(test)]
mod tests {
    use capsule_simulation::angle::Heading;
    use fastrand::Rng;
    use glam::Vec2;

    use super::*;

    #[test]
    fn battle_input_wire_order_is_stable() {
        let tick = PlayerTick {
            state: ControlState {
                stick: Vec2::new(-0.5, 0.25),
                attack: true,
                previous_reserve: true,
                ..Default::default()
            },
            aim: ViewAim {
                heading: Heading::from_degrees(-90.0),
                keeps_target: true,
            },
        };
        let frame = tick.write().expect("a tick");
        assert_eq!(frame.as_bytes(), &[0xc0, 0x20, 0x82, 0x0c, 0, 0, 0xc0]);
    }

    #[test]
    fn what_a_player_does_comes_back() {
        let tick = PlayerTick {
            state: ControlState {
                stick: Vec2::new(-0.5, 0.25),
                attack: true,
                previous_reserve: true,
                buttons: [ScreenButton::Confirm, ScreenButton::ViewRight]
                    .into_iter()
                    .collect(),
                ..ControlState::default()
            },
            aim: ViewAim {
                heading: Heading::from_degrees(-90.5),
                keeps_target: true,
            },
        };
        let read = PlayerTick::read(&tick.write().expect("a tick"));
        assert!(read.state.stick.abs_diff_eq(tick.state.stick, 5e-3));
        assert!((read.aim.heading.degrees() - tick.aim.heading.degrees()).abs() < 5e-3);
        let expected = PlayerTick {
            state: ControlState {
                stick: read.state.stick,
                ..tick.state
            },
            aim: ViewAim {
                heading: read.aim.heading,
                ..tick.aim
            },
        };
        assert_eq!(read, expected);
        let again = PlayerTick::read(&read.write().expect("a tick"));
        assert_eq!(again, read);
    }

    #[test]
    fn everything_at_once_is_still_light() {
        let mut tick = PlayerTick::default();
        tick.state.stick = Vec2::NEG_ONE.normalize();
        tick.state.buttons = ScreenButton::NAMES
            .into_iter()
            .map(|(_, button)| button)
            .collect();
        tick.state.previous_reserve = true;
        tick.aim.heading = Heading::from_degrees(-179.9);
        assert!(tick.write().expect("a tick").as_bytes().len() < 10);
    }

    #[test]
    fn a_full_tilt_stays_full() {
        for stick in [Vec2::X, Vec2::NEG_Y, Vec2::ZERO] {
            let mut tick = PlayerTick::default();
            tick.state.stick = stick;
            let read = PlayerTick::read(&tick.write().expect("a tick"));
            assert_eq!(read.state.stick, stick);
        }
    }

    #[test]
    fn anything_can_be_read_and_nothing_impossible_comes_out() {
        let mut chance = Rng::with_seed(1);
        for length in (0..InputFrame::LONGEST).cycle().take(20_000) {
            let bytes: Vec<u8> = (0..length).map(|_| chance.u8(..)).collect();
            let read = PlayerTick::read(&bytes.try_into().expect("a few bytes"));
            assert!(read.state.stick.length() < 1.0 + 1e-3);
            assert!(read.aim.heading.degrees().abs() <= 180.0);
        }
        let written = WrittenTick {
            stick: (i8::MIN, i8::MIN),
            asked: u16::MAX,
            buttons: u32::MAX,
            heading: i16::MIN.to_le_bytes(),
        };
        let read = PlayerTick::from(written);
        assert!(read.state.stick.is_finite() && read.state.stick.length() < 1.0 + 1e-3);
        assert!(read.aim.heading.degrees().abs() <= 180.0);
    }
}
