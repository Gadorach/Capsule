use capsule_script::engine::DescribedFunctions as _;
use glam::Vec2;
use rhai::{Engine, INT};

use super::ScreenState;
use super::failure::{Outcome, failure, mismatch};
use crate::board::Shared;
use crate::input::{ButtonTracker, PORT_COUNT, RumbleOrder, ScreenButton};

/// One of the controllers of the players.
#[derive(Debug, Clone)]
struct PortHandle {
    screen: Shared<ScreenState>,
    port: usize,
}

impl PortHandle {
    /// Asks something of the buttons of the controller, those of a missing one being up.
    fn asks(&self, button: &str, question: impl Fn(&ButtonTracker, ScreenButton) -> bool) -> Outcome<bool> {
        let button = button.parse().map_err(failure)?;
        let screen = self.screen.lock();
        let tracker = screen.ports.port(self.port);
        Ok(tracker.is_some_and(|tracker| question(tracker, button)))
    }

    fn order(&self, order: RumbleOrder) {
        self.screen.lock().rumbles.push(order);
    }

    fn stick(&self) -> Vec2 {
        self.screen.lock().ports.stick_of(self.port)
    }
}

/// Lets the scripts read the buttons, of every controller together or of one of them.
pub(super) fn register(engine: &mut Engine) {
    engine
        .describe_fn("pressed", ["screen", "button"], "Whether somebody has just pressed a button, on any controller.", |screen: &mut Shared<ScreenState>, button: &str| {
            asks(screen, button, ButtonTracker::is_pressed)
        })
        .describe_fn("held", ["screen", "button"], "Whether somebody holds a button down, on any controller.", |screen: &mut Shared<ScreenState>, button: &str| {
            asks(screen, button, ButtonTracker::is_held)
        })
        .describe_fn("repeated", ["screen", "button"], "Whether a button has just been pressed, or counts again as it stays down, on any controller.", |screen: &mut Shared<ScreenState>, button: &str| {
            asks(screen, button, ButtonTracker::is_repeated)
        })
        .describe_fn("repeated", ["screen", "button", "delay", "interval"], "The same, a button that stays down counting again after `delay` ticks, then every `interval` ticks.", |screen: &mut Shared<ScreenState>, button: &str, delay: INT, interval: INT| {
                asks(screen, button, repeats(delay, interval))
            },
        )
        .describe_get("stick_x", "How far the stick is to the right, from -1 to 1, all the controllers being together.", |screen: &mut Shared<ScreenState>| {
            screen.lock().ports.stick().x
        })
        .describe_get("stick_y", "How far the stick is upwards, from -1 to 1, all the controllers being together.", |screen: &mut Shared<ScreenState>| {
            screen.lock().ports.stick().y
        });
    engine
        .register_type_with_name::<PortHandle>("Port")
        .describe_get("ports", "How many controllers there can be.", |_: &mut Shared<ScreenState>| PORT_COUNT as INT)
        .describe_fn("port", ["screen", "port"], "One of the controllers, the first one being 0.", |screen: &mut Shared<ScreenState>, port: INT| {
            let port = usize::try_from(port).ok().filter(|port| *port < PORT_COUNT);
            let port = port.ok_or_else(|| mismatch("the position of a controller", "another number"))?;
            let screen = screen.clone();
            Outcome::Ok(PortHandle { screen, port })
        })
        .describe_get("is_there", "Whether the controller is plugged in.", |handle: &mut PortHandle| {
            handle.screen.lock().ports.port(handle.port).is_some()
        })
        .describe_get("name", "The name of the player when they play on another computer or with others who do, or an empty text.", |handle: &mut PortHandle| {
            handle.screen.lock().names.name(handle.port)
        })
        .describe_get("stick_x", "How far the stick is to the right, from -1 to 1.", |handle: &mut PortHandle| handle.stick().x)
        .describe_get("stick_y", "How far the stick is upwards, from -1 to 1.", |handle: &mut PortHandle| handle.stick().y)
        .describe_fn("rumble", ["port", "pattern"], "Makes the controller vibrate, following the pattern of a number.", |handle: &mut PortHandle, pattern: INT| -> Outcome<()> {
            let pattern = usize::try_from(pattern)
                .map_err(|_| mismatch("the number of a pattern", "a negative number"))?;
            let port = handle.port;
            handle.order(RumbleOrder::Start { port, pattern });
            Ok(())
        })
        .describe_fn("allow_rumble", ["port", "is_allowed"], "Tells whether the controller can vibrate.", |handle: &mut PortHandle, is_allowed: bool| {
            let port = handle.port;
            handle.order(RumbleOrder::Allow { port, is_allowed });
        })
        .describe_fn("pressed", ["port", "button"], "Whether the player has just pressed a button.", |handle: &mut PortHandle, button: &str| {
            handle.asks(button, ButtonTracker::is_pressed)
        })
        .describe_fn("held", ["port", "button"], "Whether the player holds a button down.", |handle: &mut PortHandle, button: &str| {
            handle.asks(button, ButtonTracker::is_held)
        })
        .describe_fn("repeated", ["port", "button"], "Whether a button has just been pressed, or counts again as it stays down.", |handle: &mut PortHandle, button: &str| {
            handle.asks(button, ButtonTracker::is_repeated)
        })
        .describe_fn("repeated", ["port", "button", "delay", "interval"], "The same, a button that stays down counting again after `delay` ticks, then every `interval` ticks.", |handle: &mut PortHandle, button: &str, delay: INT, interval: INT| {
                handle.asks(button, repeats(delay, interval))
            },
        );
}

/// Asks whether a button that stays down counts again after some ticks.
fn repeats(delay: INT, interval: INT) -> impl Fn(&ButtonTracker, ScreenButton) -> bool {
    let [delay, interval] = [delay, interval].map(|ticks| u32::try_from(ticks).unwrap_or_default());
    move |tracker, button| tracker.is_repeated_every(button, delay, interval)
}

fn asks(
    screen: &Shared<ScreenState>,
    button: &str,
    question: impl Fn(&ButtonTracker, ScreenButton) -> bool,
) -> Outcome<bool> {
    let button = button.parse().map_err(failure)?;
    Ok(question(screen.lock().ports.together(), button))
}
