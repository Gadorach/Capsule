use std::fmt;

use gilrs::ff::{BaseEffect, BaseEffectType, Effect, EffectBuilder, Error, Replay, Ticks};
use gilrs::{GamepadId, Gilrs};

/// Milliseconds after which the vibration starts again, as long as it is on.
const PERIOD: u32 = 1000;

/// What makes a gamepad vibrate.
pub struct Motor {
    effect: Effect,
    is_on: bool,
}

impl Motor {
    /// Takes the motor of a gamepad, `strength` going from 0 to 1.
    ///
    /// # Errors
    /// Fails when the gamepad has none.
    pub fn new(system: &mut Gilrs, gamepad: GamepadId, strength: f32) -> Result<Self, Error> {
        let effect = EffectBuilder::new()
            .add_effect(BaseEffect {
                kind: BaseEffectType::Strong { magnitude: u16::MAX },
                scheduling: Replay {
                    play_for: Ticks::from_ms(PERIOD),
                    ..Replay::default()
                },
                ..BaseEffect::default()
            })
            .gain(strength.clamp(0.0, 1.0))
            .gamepads(&[gamepad])
            .finish(system)?;
        Ok(Self { effect, is_on: false })
    }

    /// Makes the gamepad vibrate or stop.
    ///
    /// # Errors
    /// Fails when the system does not listen any more.
    pub fn turn(&mut self, is_on: bool) -> Result<(), Error> {
        if is_on == self.is_on {
            return Ok(());
        }
        self.is_on = is_on;
        if is_on {
            self.effect.play()
        } else {
            self.effect.stop()
        }
    }
}

impl fmt::Debug for Motor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Motor")
            .field("is_on", &self.is_on)
            .finish_non_exhaustive()
    }
}
