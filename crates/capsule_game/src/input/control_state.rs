use capsule_screen::input::{ScreenButton, ScreenButtons, ScreenInput};
use glam::Vec2;

use super::bindings::{BattleControl, Control};

/// Tilt of a stick from which it counts as a direction, which is 30 out of the 72 of the original.
const DIRECTION_TILT: f32 = 30.0 / 72.0;
/// Least part of the tilt that goes along an axis for its direction to count, for eight directions of the same width.
const DIRECTION_PART: f32 = 0.382_683_43;
/// Directions of the stick of the movements, up, down, left and right.
const DIRECTIONS: [ScreenButton; 4] = [
    ScreenButton::Up,
    ScreenButton::Down,
    ScreenButton::Left,
    ScreenButton::Right,
];
/// Directions of the stick of the view, up, down, left and right.
pub(super) const VIEW: [ScreenButton; 4] = [
    ScreenButton::ViewUp,
    ScreenButton::ViewDown,
    ScreenButton::ViewLeft,
    ScreenButton::ViewRight,
];

/// What the player asks for at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ControlState {
    /// Tilt of the stick, X to the right and Y ahead, of length 1 at most.
    pub stick: Vec2,
    /// Whether jumping is asked.
    pub jump: bool,
    /// Whether attacking is asked.
    pub attack: bool,
    /// Whether the special attack is asked.
    pub special: bool,
    /// Whether the burst is asked.
    pub burst: bool,
    /// Whether the next enemy is asked.
    pub next_target: bool,
    /// Whether the previous enemy is asked.
    pub previous_target: bool,
    /// Whether an ally is asked.
    pub ally_target: bool,
    /// Whether the chosen borg of the reserve is asked.
    pub exchange: bool,
    /// Whether the choice of the next borg of the reserve is asked.
    pub next_reserve: bool,
    /// Whether the choice of the previous borg of the reserve is asked.
    pub previous_reserve: bool,
    /// Buttons that only matter on the screens.
    pub buttons: ScreenButtons,
}

impl ControlState {
    /// What the keys of a device ask for, `is_down` telling whether one of those of a control is down.
    pub fn of_keys(is_down: impl Fn(Control) -> bool) -> Self {
        let is_asked = |control| is_down(Control::Battle(control));
        let axis = |less, more| f32::from(u8::from(is_asked(more))) - f32::from(u8::from(is_asked(less)));
        let stick = Vec2::new(
            axis(BattleControl::Left, BattleControl::Right),
            axis(BattleControl::Back, BattleControl::Ahead),
        );
        let buttons = ScreenButton::NAMES.into_iter().map(|(_, button)| button);
        Self {
            stick: stick.clamp_length_max(1.0),
            jump: is_asked(BattleControl::Jump),
            attack: is_asked(BattleControl::Attack),
            special: is_asked(BattleControl::Special),
            burst: is_asked(BattleControl::Burst),
            next_target: is_asked(BattleControl::NextTarget),
            previous_target: is_asked(BattleControl::PreviousTarget),
            ally_target: is_asked(BattleControl::AllyTarget),
            exchange: is_asked(BattleControl::Exchange),
            next_reserve: is_asked(BattleControl::NextReserve),
            previous_reserve: is_asked(BattleControl::PreviousReserve),
            buttons: buttons
                .filter(|button| is_down(Control::Screen(*button)))
                .collect(),
        }
    }

    /// What two devices ask for together, the most tilted stick winning.
    #[must_use]
    pub fn or(self, other: Self) -> Self {
        Self {
            stick: if other.stick.length_squared() > self.stick.length_squared() {
                other.stick
            } else {
                self.stick
            },
            jump: self.jump || other.jump,
            attack: self.attack || other.attack,
            special: self.special || other.special,
            burst: self.burst || other.burst,
            next_target: self.next_target || other.next_target,
            previous_target: self.previous_target || other.previous_target,
            ally_target: self.ally_target || other.ally_target,
            exchange: self.exchange || other.exchange,
            next_reserve: self.next_reserve || other.next_reserve,
            previous_reserve: self.previous_reserve || other.previous_reserve,
            buttons: self.buttons.or(other.buttons),
        }
    }

    /// What is asked of a screen, the stick giving directions.
    #[must_use]
    pub fn screen_input(&self) -> ScreenInput {
        ScreenInput {
            buttons: self.buttons.or(tilted(self.stick, DIRECTIONS)),
            stick: self.stick,
        }
    }
}

/// The directions a stick is tilted to, among those given for up, down, left and right.
pub(super) fn tilted(stick: Vec2, [up, down, left, right]: [ScreenButton; 4]) -> ScreenButtons {
    let directions = [
        (stick.y, up),
        (-stick.y, down),
        (-stick.x, left),
        (stick.x, right),
    ];
    let length = stick.length();
    let least = DIRECTION_PART * length;
    let tilted = directions
        .into_iter()
        .filter(|(tilt, _)| length >= DIRECTION_TILT && *tilt > least);
    tilted.map(|(_, button)| button).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_most_tilted_stick_wins_and_buttons_add_up() {
        let keyboard = ControlState {
            stick: Vec2::X,
            jump: true,
            ..ControlState::default()
        };
        let gamepad = ControlState {
            stick: Vec2::new(0.0, 0.5),
            attack: true,
            ..ControlState::default()
        };
        let state = keyboard.or(gamepad);
        assert_eq!(state.stick, Vec2::X);
        assert!(state.jump && state.attack && !state.special);
    }

    #[test]
    fn the_stick_gives_directions() {
        let state = ControlState {
            stick: Vec2::new(-0.8, 0.2),
            buttons: ScreenButtons::from_iter([ScreenButton::Confirm]),
            ..ControlState::default()
        };
        let ScreenInput { buttons, stick } = state.screen_input();
        assert_eq!(stick, state.stick);
        assert!(buttons.contains(ScreenButton::Left) && buttons.contains(ScreenButton::Confirm));
        assert!(!buttons.contains(ScreenButton::Up));
    }

    #[test]
    fn a_stick_has_eight_directions() {
        let count = |x, y| {
            let buttons = tilted(Vec2::new(x, y), DIRECTIONS);
            DIRECTIONS
                .iter()
                .filter(|button| buttons.contains(**button))
                .count()
        };
        assert_eq!(
            [
                count(0.4, 0.0),
                count(0.42, 0.0),
                count(0.9, 0.3),
                count(0.5, 0.3)
            ],
            [0, 1, 1, 2]
        );
    }

    #[test]
    fn opposite_keys_cancel_each_other() {
        let state = ControlState::of_keys(|control| {
            matches!(
                control,
                Control::Battle(BattleControl::Left | BattleControl::Right | BattleControl::Ahead)
                    | Control::Screen(ScreenButton::Start)
            )
        });
        assert_eq!(state.stick, Vec2::Y);
        assert!(state.buttons.contains(ScreenButton::Start) && !state.attack);
    }
}
