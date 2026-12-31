use capsule_script::engine::DescribedFunctions as _;
use rhai::{Array, Dynamic, Engine, INT};

use super::ScreenState;
use super::failure::{Outcome, failure};
use crate::board::Shared;
use crate::saved::{SaveNumber, SaveSlot};

/// One of the saves of a screen, as its script uses it.
#[derive(Debug, Clone)]
struct SaveHandle {
    screen: Shared<ScreenState>,
    slot: SaveSlot,
}

impl SaveHandle {
    fn saved(&self, name: &str) -> Dynamic {
        let screen = self.screen.lock();
        let name = screen.saved.used_part(self.slot, name);
        screen.saved.slot(self.slot).get(&name).unwrap_or_default()
    }

    fn keep(&self, name: &str, part: Dynamic) {
        let screen = self.screen.lock();
        let name = screen.saved.used_part(self.slot, name);
        screen.saved.slot(self.slot).set(name, part);
    }

    fn save(&self) {
        self.screen.lock().asked_saves.insert(self.slot);
    }
}

/// Gives the scripts what is kept, the screen itself being the save of the player.
pub(super) fn register(engine: &mut Engine) {
    engine
        .register_type_with_name::<SaveHandle>("Save")
        .describe_get(
            "saves",
            "The save of the player, then those of the others who come to trade or to play.",
            |screen: &mut Shared<ScreenState>| -> Array {
                let slots: Vec<SaveSlot> = screen.lock().saved.slots().collect();
                let handles = slots.into_iter().map(|slot| {
                    Dynamic::from(SaveHandle {
                        screen: screen.clone(),
                        slot,
                    })
                });
                handles.collect()
            },
        )
        .describe_fn(
            "saved",
            ["save", "name"],
            "A copy of a part of the save, or nothing.",
            |save: &mut SaveHandle, name: &str| save.saved(name),
        )
        .describe_fn(
            "keep",
            ["save", "name", "part"],
            "Replaces a part of the save, which is only written once `save` is called.",
            |save: &mut SaveHandle, name: &str, part: Dynamic| {
                save.keep(name, part);
            },
        )
        .describe_fn("save", ["save"], "Writes the save.", |save: &mut SaveHandle| {
            save.save()
        })
        .describe_fn(
            "saved",
            ["screen", "name"],
            "A copy of a part of the save of the player, or nothing.",
            |screen: &mut Shared<ScreenState>, name: &str| of_player(screen).saved(name),
        )
        .describe_fn(
            "keep",
            ["screen", "name", "part"],
            "Replaces a part of the save of the player, which is only written once `save` is called.",
            |screen: &mut Shared<ScreenState>, name: &str, part: Dynamic| of_player(screen).keep(name, part),
        )
        .describe_fn(
            "save",
            ["screen"],
            "Writes the save of the player.",
            |screen: &mut Shared<ScreenState>| of_player(screen).save(),
        )
        .describe_get(
            "save_number",
            "Which save the player plays with.",
            |screen: &mut Shared<ScreenState>| -> INT { screen.lock().saved.player.number().into() },
        )
        .describe_fn(
            "saved_in",
            ["screen", "number", "name"],
            "A copy of a part of any save of the player, or nothing. It is always the one that has this name.",
            saved_in,
        )
        .describe_fn(
            "replace_part",
            ["screen", "name", "other"],
            "Uses another part of the save of the player under a name from now on, the one with this name staying as it is.",
            |screen: &mut Shared<ScreenState>, name: &str, other: &str| {
                let screen = screen.lock();
                screen.saved.player.replace_part(name.to_owned(), other.to_owned());
            },
        )
        .describe_fn(
            "use_own_parts",
            ["screen"],
            "Uses every part of the save of the player under its own name again.",
            |screen: &mut Shared<ScreenState>| screen.lock().saved.player.use_own_parts(),
        )
        .describe_fn(
            "used_part",
            ["screen", "name"],
            "The name of the part of the save of the player that is used under a name.",
            |screen: &mut Shared<ScreenState>, name: &str| screen.lock().saved.player.used_part(name),
        )
        .describe_fn(
            "choose_save",
            ["screen", "number"],
            "Plays with another save of the player from now on, or with a new one.",
            choose_save,
        );
}

/// A copy of a part of any save of the player, or nothing.
fn saved_in(screen: &mut Shared<ScreenState>, number: INT, name: &str) -> Outcome<Dynamic> {
    let save = screen.lock().saved.player.numbered(numbered(number)?);
    Ok(save.and_then(|save| save.get(name)).unwrap_or_default())
}

/// Plays with another save of the player from now on, or with a new one.
fn choose_save(screen: &mut Shared<ScreenState>, number: INT) -> Outcome<()> {
    screen.lock().saved.player.choose(numbered(number)?);
    Ok(())
}

fn numbered(number: INT) -> Outcome<SaveNumber> {
    SaveNumber::try_from(number).map_err(failure)
}

fn of_player(screen: &Shared<ScreenState>) -> SaveHandle {
    SaveHandle {
        screen: screen.clone(),
        slot: SaveSlot::Player,
    }
}
