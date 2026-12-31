use capsule_script::engine::DescribedFunctions as _;
use rhai::serde::from_dynamic;
use rhai::{Dynamic, Engine, INT, Map};

use super::ScreenState;
use super::failure::{Outcome, mismatch};
use crate::board::Shared;
use crate::computer::{AskedKey, ComputerOrder};

/// Gives the scripts what they need to change how the computer shows the game and what its keys do.
pub(super) fn register(engine: &mut Engine) {
    engine
        .describe_get(
            "watches_computer",
            "Whether the screen is told how the computer shows the game and what its keys do.",
            |screen: &mut Shared<ScreenState>| screen.lock().watches_computer,
        )
        .describe_set(
            "watches_computer",
            "Whether the screen is told how the computer shows the game and what its keys do.",
            |screen: &mut Shared<ScreenState>, watches: bool| {
                screen.lock().watches_computer = watches;
            },
        )
        .describe_get(
            "computer",
            "What is known of the computer: `shown`, `resolutions`, `samples`, `devices` with the keys of their `controls`, and the place of the key that is `awaited`.\nThere is nothing before the screen watches it, nor in a game that other computers play too.",
            |screen: &mut Shared<ScreenState>| screen.lock().computer.clone(),
        )
        .describe_get(
            "pointer",
            "Where the mouse is: `x` and `y` from -1 to 1, to the right and upwards, `is_down` and `is_pressed` for its main button.\nThere is nothing when it is not on the picture.",
            |screen: &mut Shared<ScreenState>| pointer(&mut screen.lock()),
        )
        .describe_fn(
            "show_game",
            ["screen", "shown"],
            "Shows the game in another way, `shown` having every field of `screen.computer.shown`.",
            |screen: &mut Shared<ScreenState>, shown: Dynamic| -> Outcome<()> {
                order(screen, ComputerOrder::Show(from_dynamic(&shown)?));
                Ok(())
            },
        )
        .describe_fn(
            "await_key",
            ["screen", "device", "control", "place"],
            "Gives a control the next key that the player presses on a device.\n`place` is the position of the key it replaces, one more being added after the last one.",
            |screen: &mut Shared<ScreenState>, device: &str, control: &str, place: INT| -> Outcome<()> {
                order(screen, ComputerOrder::AwaitKey(asked(device, control, place)?));
                Ok(())
            },
        )
        .describe_fn(
            "keep_keys",
            ["screen"],
            "Does not wait for any key any more.",
            |screen: &mut Shared<ScreenState>| order(screen, ComputerOrder::KeepKeys),
        )
        .describe_fn(
            "remove_key",
            ["screen", "device", "control", "place"],
            "Takes a key away from a control, by its position.",
            |screen: &mut Shared<ScreenState>, device: &str, control: &str, place: INT| -> Outcome<()> {
                order(screen, ComputerOrder::RemoveKey(asked(device, control, place)?));
                Ok(())
            },
        )
        .describe_fn(
            "reset_keys",
            ["screen", "device"],
            "Gives a device its usual keys back.",
            |screen: &mut Shared<ScreenState>, device: &str| {
                order(screen, ComputerOrder::ResetKeys(device.to_owned()));
            },
        );
}

fn pointer(state: &mut ScreenState) -> Dynamic {
    state.pointer.read();
    let Some(place) = state.pointer.place() else {
        return Dynamic::UNIT;
    };
    let mut told = Map::new();
    for (name, value) in [("x", place.x), ("y", place.y)] {
        told.insert(name.into(), value.into());
    }
    told.insert("is_down".into(), state.pointer.is_down().into());
    told.insert("is_pressed".into(), state.pointer.is_pressed().into());
    told.into()
}

fn asked(device: &str, control: &str, place: INT) -> Outcome<AskedKey> {
    Ok(AskedKey {
        device: device.to_owned(),
        control: control.to_owned(),
        place: usize::try_from(place).map_err(|_| mismatch("the position of a key", "a negative number"))?,
    })
}

fn order(screen: &Shared<ScreenState>, order: ComputerOrder) {
    screen.lock().computer_orders.push(order);
}
