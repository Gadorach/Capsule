use capsule_content::definition::battle::BattlePlan;
use capsule_content::definition::common::{DefinitionId, LocalisedText};
use capsule_script::engine::DescribedFunctions as _;
use glam::{Vec2, Vec3};
use rhai::{Array, Dynamic, Engine, INT, ImmutableString, Map};

use super::ScreenState;
use super::failure::{Outcome, colour, decimal, failure, mismatch};
use super::fitting_field::told;
use super::layer_functions::LayerHandle;
use crate::battle::UnknownShot;
use crate::board::{OwnFitting, PictureEcho, Shared, Veil};
use crate::player::ScreenRequest;

/// Name of the type of a screen.
pub(crate) const SCREEN: &str = "Screen";

/// Gives the scripts what they need to make a screen.
pub(super) fn register(engine: &mut Engine) {
    engine
        .register_type_with_name::<Shared<ScreenState>>(SCREEN)
        .describe_get(
            "values",
            "The values of the definition of the screen.",
            |screen: &mut Shared<ScreenState>| screen.lock().values.clone(),
        )
        .describe_get(
            "arguments",
            "What the screen before has given to this one.",
            |screen: &mut Shared<ScreenState>| screen.lock().arguments.clone(),
        )
        .describe_set(
            "stay",
            "What the screen is given when it is opened again as it is, for a content that has changed. It is not while there is nothing.",
            |screen: &mut Shared<ScreenState>, stay: Dynamic| {
                screen.lock().stay = stay.try_cast();
            },
        )
        .describe_get(
            "spread",
            "Width and height of what the picture shows, 1 being those of what the original shows.",
            |screen: &mut Shared<ScreenState>| told(screen.lock().spread),
        )
        .describe_get(
            "clock",
            "Ticks all the screens have run since the game has started.",
            |screen: &mut Shared<ScreenState>| INT::from(screen.lock().clock.ticks()),
        )
        .describe_fn(
            "layer",
            ["screen"],
            "Adds a layer over the others.",
            |screen: &mut Shared<ScreenState>| LayerHandle {
                layer: screen.lock().add_layer(),
                screen: screen.clone(),
                fitting: OwnFitting::default(),
            },
        )
        .describe_fn(
            "variable",
            ["screen", "number", "text"],
            "Gives the text that replaces a numbered place in the texts shown after it.",
            |screen: &mut Shared<ScreenState>, number: INT, text: &str| {
                let number =
                    usize::try_from(number).map_err(|_| mismatch("a positive number", "a negative one"))?;
                screen.lock().variables.insert(number, text.to_owned());
                Outcome::Ok(())
            },
        )
        .describe_fn(
            "told_as",
            ["screen", "name", "text"],
            "Tells what the player does, under a name, to those who do not see the screen.",
            |screen: &mut Shared<ScreenState>, name: &str, text: &str| {
                screen.lock().told.insert(name.to_owned(), text.to_owned());
            },
        )
        .describe_fn(
            "random",
            ["screen", "count"],
            "A number drawn from 0, under `count`.",
            |screen: &mut Shared<ScreenState>, count: INT| screen.lock().random.i64(0..count.max(1)),
        );
    engine.describe_fn(
        "translate",
        ["screen", "text"],
        "A text of the content in the language of the player.",
        |screen: &mut Shared<ScreenState>, text: Dynamic| translate(screen, &text),
    );
    register_colours(engine);
    register_requests(engine);
    register_battle(engine);
}

fn register_battle(engine: &mut Engine) {
    engine
        .describe_get(
            "battle",
            "What happens in the battle under the screen, or nothing.",
            |screen: &mut Shared<ScreenState>| screen.lock().battle.clone(),
        )
        .describe_get(
            "runs_battle",
            "Whether the battle goes on.",
            |screen: &mut Shared<ScreenState>| screen.lock().direction.runs,
        )
        .describe_set(
            "runs_battle",
            "Whether the battle goes on.",
            |screen: &mut Shared<ScreenState>, runs: bool| {
                screen.lock().direction.runs = runs;
            },
        )
        .describe_get(
            "plays_battle",
            "Whether the units of the battle play and its time passes, once it goes on.",
            |screen: &mut Shared<ScreenState>| screen.lock().direction.is_played,
        )
        .describe_set(
            "plays_battle",
            "Whether the units of the battle play and its time passes, once it goes on.",
            |screen: &mut Shared<ScreenState>, plays: bool| {
                screen.lock().direction.is_played = plays;
            },
        )
        .describe_get(
            "hears_battle",
            "Whether the units of the battle are heard.",
            |screen: &mut Shared<ScreenState>| screen.lock().direction.is_heard,
        )
        .describe_set(
            "hears_battle",
            "Whether the units of the battle are heard.",
            |screen: &mut Shared<ScreenState>, hears: bool| {
                screen.lock().direction.is_heard = hears;
            },
        )
        .describe_get(
            "leaves_path",
            "Whether the players leave what the cameras of the battle show instead of them, when they can.",
            |screen: &mut Shared<ScreenState>| screen.lock().direction.leaves_path,
        )
        .describe_set(
            "leaves_path",
            "Whether the players leave what the cameras of the battle show instead of them, when they can.",
            |screen: &mut Shared<ScreenState>, leaves: bool| {
                screen.lock().direction.leaves_path = leaves;
            },
        )
        .describe_get(
            "forgets_presses",
            "Whether the buttons already down as the battle goes on do nothing until they are pressed again.",
            |screen: &mut Shared<ScreenState>| screen.lock().direction.forgets_presses,
        )
        .describe_set(
            "forgets_presses",
            "Whether the buttons already down as the battle goes on do nothing until they are pressed again.",
            |screen: &mut Shared<ScreenState>, forgets: bool| {
                screen.lock().direction.forgets_presses = forgets;
            },
        )
        .describe_set(
            "battle_shot",
            "What the cameras of the battle show, by its name.",
            |screen: &mut Shared<ScreenState>, shot: ImmutableString| {
                screen.lock().direction.shot = shot.parse().map_err(|error: UnknownShot| failure(error))?;
                Outcome::Ok(())
            },
        );
}

fn register_colours(engine: &mut Engine) {
    engine
        .describe_fn("background", ["screen", "red", "green", "blue"], "Gives the colour behind every layer.\nEach part goes from 0 to 1.", |screen: &mut Shared<ScreenState>, red: Dynamic, green: Dynamic, blue: Dynamic| {
                screen.lock().board.background = colour(&[red, green, blue])?;
                Outcome::Ok(())
            },
        )
        .describe_fn("echo", ["screen", "opacity", "size"], "Shows the last picture again under the new one, `size` being its width and its height, 1 being those of the screen.", |screen: &mut Shared<ScreenState>, opacity: Dynamic, size: Array| {
                let echo = PictureEcho {
                    opacity: decimal(&opacity)?.clamp(0.0, 1.0),
                    size: listed_size(&size)?,
                };
                screen.lock().board.echo = (echo.opacity > 0.0).then_some(echo);
                Outcome::Ok(())
            },
        )
        .describe_fn("veil", ["screen", "tint", "opacity"], "Hides the screen under a colour, `opacity` going from 0 to 1.", |screen: &mut Shared<ScreenState>, tint: Array, opacity: Dynamic| {
                let colour = listed_colour(&tint)?;
                let opacity = decimal(&opacity)?.clamp(0.0, 1.0);
                screen.lock().cover(Veil::still(colour, opacity));
                Outcome::Ok(())
            },
        )
        .describe_fn("fade_out", ["screen", "tint", "ticks"], "Hides the screen little by little under a colour, in some ticks.", |screen: &mut Shared<ScreenState>, tint: Array, ticks: INT| {
                fade(screen, &tint, [0.0, 1.0], ticks)
            },
        )
        .describe_fn("fade_in", ["screen", "tint", "ticks"], "Shows the screen little by little from under a colour, in some ticks.", |screen: &mut Shared<ScreenState>, tint: Array, ticks: INT| {
                fade(screen, &tint, [1.0, 0.0], ticks)
            },
        )
        .describe_get("is_fading", "Whether the screen is being hidden or shown.", |screen: &mut Shared<ScreenState>| {
            screen.lock().board.veil.is_fading()
        });
}

fn register_requests(engine: &mut Engine) {
    engine
        .describe_fn(
            "open",
            ["screen", "next"],
            "Goes to another screen.",
            |screen: &mut Shared<ScreenState>, name: &str| open(screen, name, Map::new()),
        )
        .describe_fn(
            "open",
            ["screen", "next", "arguments"],
            "Goes to another screen, which finds `arguments` in `screen.arguments`.",
            |screen: &mut Shared<ScreenState>, name: &str, arguments: Map| open(screen, name, arguments),
        )
        .describe_fn(
            "visit",
            ["screen", "next", "arguments"],
            "Goes to another screen, this one going on once the other closes.",
            |screen: &mut Shared<ScreenState>, name: &str, arguments: Map| visit(screen, name, arguments),
        )
        .describe_get(
            "can_close",
            "Whether something goes on once the screen closes.",
            |screen: &mut Shared<ScreenState>| screen.lock().can_close,
        )
        .describe_fn(
            "close",
            ["screen"],
            "Goes back to the screen that waits for this one.",
            |screen: &mut Shared<ScreenState>| {
                screen.lock().request = Some(ScreenRequest::Close);
            },
        )
        .describe_fn(
            "fight",
            ["screen", "battle", "next", "arguments"],
            "Starts a battle that a table describes, with another screen over it.",
            |screen: &mut Shared<ScreenState>, battle: Dynamic, name: &str, arguments: Map| {
                fight(screen, &battle, name, arguments)
            },
        )
        .describe_fn(
            "quit",
            ["screen"],
            "Leaves the game.",
            |screen: &mut Shared<ScreenState>| {
                screen.lock().request = Some(ScreenRequest::Quit);
            },
        );
}

/// The text in the language of the player, or an empty one when there is nothing to read.
fn translate(screen: &Shared<ScreenState>, text: &Dynamic) -> Outcome<String> {
    let text: LocalisedText = rhai::serde::from_dynamic(text)?;
    let state = screen.lock();
    let languages = state.shelf.library().languages.iter().map(String::as_str);
    Ok(text.in_languages(languages).unwrap_or_default().to_owned())
}

fn open(screen: &Shared<ScreenState>, name: &str, arguments: Map) -> Outcome<()> {
    let screen_id: DefinitionId = name.parse().map_err(failure)?;
    screen.lock().request = Some(ScreenRequest::Open {
        screen: screen_id,
        arguments,
    });
    Ok(())
}

/// Asks for another screen, this one going on once the other closes.
fn visit(screen: &Shared<ScreenState>, name: &str, arguments: Map) -> Outcome<()> {
    let screen_id: DefinitionId = name.parse().map_err(failure)?;
    screen.lock().request = Some(ScreenRequest::Visit {
        screen: screen_id,
        arguments,
    });
    Ok(())
}

/// Asks for a battle with another screen over it.
fn fight(screen: &Shared<ScreenState>, battle: &Dynamic, name: &str, arguments: Map) -> Outcome<()> {
    let plan: BattlePlan = rhai::serde::from_dynamic(battle)?;
    let overlay: DefinitionId = name.parse().map_err(failure)?;
    screen.lock().request = Some(ScreenRequest::Fight {
        plan: Box::new(plan),
        screen: overlay,
        arguments,
    });
    Ok(())
}

fn fade(screen: &Shared<ScreenState>, tint: &Array, opacities: [f32; 2], ticks: INT) -> Outcome<()> {
    let colour = listed_colour(tint)?;
    let ticks = u32::try_from(ticks).map_err(|_| mismatch("a number of ticks", "a negative number"))?;
    screen.lock().cover(Veil::fading(colour, opacities, ticks));
    Ok(())
}

fn listed_size(size: &Array) -> Outcome<Vec2> {
    let [width, height] = size.as_slice() else {
        return Err(mismatch("a width and a height", "a list of another length"));
    };
    Ok(Vec2::new(decimal(width)?, decimal(height)?))
}

fn listed_colour(tint: &Array) -> Outcome<Vec3> {
    <&[Dynamic; 3]>::try_from(tint.as_slice())
        .map_err(|_| mismatch("red, green and blue", "a list of another length"))
        .and_then(colour)
}
