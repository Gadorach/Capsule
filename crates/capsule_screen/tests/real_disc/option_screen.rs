//! The options, on the whole window.

use capsule_content::definition::common::DefinitionId;
use capsule_screen::board::{Shared, SoundMix, SoundOrder};
use capsule_screen::computer::{AskedKey, ComputerOrder, ComputerSheet, ControlKeys, DeviceSheet, ShownGame};
use capsule_screen::input::ScreenButton;
use capsule_screen::player::ScreenRequest;
use capsule_screen::saved::SavedData;
use glam::Vec2;
use rhai::serde::to_dynamic;
use rhai::{Dynamic, Map};

use super::screen_run::{ScreenRun, script_value, shelves};

/// Something that the options turn on.
const MOD: &str = "modes";
/// Ticks the title takes to go to its menu, and from there to the options.
const READY: usize = 120;
/// Ticks a page takes to come.
const TURN: usize = 10;

const SHOWN: ShownGame = ShownGame {
    full_screen: false,
    fills_window: true,
    vertical_sync: true,
    resolution: 100,
    samples: 4,
    counts_pictures: false,
};

fn name() -> DefinitionId {
    MOD.parse().expect("a valid name")
}

/// The options of every disc, with what is known of the computer if anything is.
fn show(computer: Option<&ComputerSheet>) -> Vec<ScreenRun> {
    let shown = shelves().iter().map(|shelf| {
        let arguments: Map = script_value("#{ selected: 5 }").cast();
        let mut run = ScreenRun::open(shelf, "title", &SavedData::default(), arguments);
        run.wait(READY);
        run.press(ScreenButton::Confirm);
        if let Some(computer) = computer {
            tell(&run, computer);
        }
        run.wait(READY);
        run
    });
    shown.collect()
}

fn tell(run: &ScreenRun, computer: &ComputerSheet) {
    let computer = to_dynamic(computer).expect("a value of a script");
    run.player().tell_computer(computer);
}

fn computer() -> ComputerSheet {
    let control = |id, moment, keys: &[&str]| ControlKeys {
        id,
        name: id.to_owned(),
        moment,
        keys: keys.iter().map(|key| (*key).to_owned()).collect(),
    };
    ComputerSheet {
        shown: SHOWN,
        resolutions: vec![50, 100, 200],
        samples: vec![1, 4],
        devices: vec![DeviceSheet {
            id: "keyboard".to_owned(),
            name: "Keyboard".to_owned(),
            is_used: true,
            controls: vec![
                control("jump", "battle", &["Space"]),
                control("menu", "window", &[]),
                control("confirm", "screens", &["Enter", "J"]),
            ],
        }],
        awaited: None,
    }
}

fn asked(control: &str, place: usize) -> AskedKey {
    AskedKey {
        device: "keyboard".to_owned(),
        control: control.to_owned(),
        place,
    }
}

/// How loud everything is since the last call, if it has changed.
fn mix(run: &ScreenRun) -> Option<SoundMix> {
    let mut mixes = run.take_sounds().into_iter().filter_map(|order| match order {
        SoundOrder::Mix(mix) => Some(mix),
        _ => None,
    });
    mixes.next_back()
}

/// Presses the main button of the mouse over the first place that does something.
fn click(run: &mut ScreenRun, act: &str, place: i64) {
    let zones = run.held(&["board", "zones"]).into_array().expect("a list");
    let middle = zones.into_iter().map(Dynamic::cast::<Map>).find_map(|zone| {
        let is_it = zone["act"].clone().into_string().expect("a name") == act
            && zone["place"].as_int().is_ok_and(|other| other == place);
        is_it.then(|| zone["middle"].clone().into_array().expect("a place"))
    });
    let middle = middle.unwrap_or_else(|| panic!("nothing does `{act}` at {place}"));
    let at = |axis: usize| middle[axis].as_float().expect("a number");
    let half = Vec2::new(320.0, 240.0);
    run.player().point(Some(Vec2::new(at(0), at(1)) / half));
    run.player().press_pointer(true);
    run.wait(1);
    run.player().press_pointer(false);
    run.wait(1);
}

#[test]
fn a_volume_goes_by_hundredths() {
    for mut run in show(None) {
        run.take_sounds();
        run.press(ScreenButton::Down);
        run.press(ScreenButton::Left);
        let quieter = mix(&run).expect("the music is quieter");
        assert_eq!((quieter.music, quieter.effects), (0.95, 1.0));
        // The original keeps the nearest of its steps.
        run.press(ScreenButton::Left);
        run.press(ScreenButton::Left);
        assert_eq!(mix(&run).map(|mix| mix.music), Some(0.85));
        let kept = run
            .saved
            .get("options")
            .expect("the options are kept")
            .cast::<Map>();
        assert_eq!(kept["music"].as_int(), Ok(2));
        // The usual settings are the last line.
        run.press(ScreenButton::Up);
        run.press(ScreenButton::Up);
        run.press(ScreenButton::Confirm);
        assert_eq!(mix(&run).map(|mix| mix.music), Some(1.0));
    }
}

#[test]
fn a_mode_is_turned_on() {
    for mut run in show(None) {
        run.press(ScreenButton::Next);
        run.wait(TURN);
        let lines = run.held(&["board", "lines"]).into_array().expect("a list");
        let mods = run
            .held(&["board", "mods", "lines"])
            .into_array()
            .expect("a list");
        assert_eq!(lines.len(), mods.len());
        let mut names = mods.into_iter().map(|line| line.cast::<Map>()["id"].clone());
        let own = names.position(|id| id.into_string().is_ok_and(|id| id == MOD));
        for _ in 0..own.expect("the mode is there") {
            run.press(ScreenButton::Down);
        }
        run.press(ScreenButton::Confirm);
        run.press(ScreenButton::Cancel);
        run.wait(READY);
        let Some(ScreenRequest::Reload { choices, .. }) = run.request else {
            panic!("the content stays the same");
        };
        assert_eq!(choices.modifications.get(&name()), Some(&true));
    }
}

#[test]
fn the_options_are_left_without_loading_anything_again() {
    for mut run in show(None) {
        run.press(ScreenButton::Previous);
        run.press(ScreenButton::Cancel);
        run.wait(READY);
        assert_eq!(run.held(&["phase"]).into_string().as_deref(), Ok("menu"));
        assert!(run.request.is_none() && !run.player().watches_computer());
    }
}

#[test]
fn the_names_of_those_who_made_the_game_are_shown() {
    for mut run in show(None) {
        run.press(ScreenButton::Previous);
        run.wait(TURN);
        run.press(ScreenButton::Up);
        run.press(ScreenButton::Confirm);
        run.wait(TURN);
        assert_eq!(run.held(&["phase"]).into_string().as_deref(), Ok("credits"));
        run.press(ScreenButton::Cancel);
        assert_eq!(run.held(&["phase"]).into_string().as_deref(), Ok("options"));
    }
}

#[test]
fn the_game_is_shown_in_another_way() {
    for mut run in show(Some(&computer())) {
        assert!(run.player().watches_computer());
        // The sharpness comes after the display and the shape.
        run.press(ScreenButton::Down);
        run.press(ScreenButton::Down);
        run.press(ScreenButton::Right);
        let sharper = ShownGame {
            resolution: 200,
            ..SHOWN
        };
        assert_eq!(
            run.player().take_computer_orders(),
            [ComputerOrder::Show(sharper)]
        );
        tell(
            &run,
            &ComputerSheet {
                shown: sharper,
                ..computer()
            },
        );
        run.wait(1);
        // There is nothing over the last one.
        run.press(ScreenButton::Right);
        assert_eq!(run.player().take_computer_orders(), []);
        // The usual settings are the last line.
        for _ in 0..3 {
            run.press(ScreenButton::Up);
        }
        run.press(ScreenButton::Confirm);
        assert_eq!(run.player().take_computer_orders(), [ComputerOrder::Show(SHOWN)]);
    }
}

#[test]
fn the_picture_takes_the_shape_of_the_original() {
    for mut run in show(Some(&computer())) {
        run.press(ScreenButton::Down);
        run.press(ScreenButton::Left);
        let narrow = ShownGame {
            fills_window: false,
            ..SHOWN
        };
        assert_eq!(run.player().take_computer_orders(), [ComputerOrder::Show(narrow)]);
    }
}

#[test]
fn a_control_is_given_another_key() {
    for mut run in show(Some(&computer())) {
        run.press(ScreenButton::Next);
        run.press(ScreenButton::Next);
        run.wait(TURN);
        run.press(ScreenButton::Right);
        run.press(ScreenButton::Confirm);
        let awaited = Some(asked("jump", 1));
        assert_eq!(
            run.player().take_computer_orders(),
            [ComputerOrder::AwaitKey(asked("jump", 1))]
        );
        tell(
            &run,
            &ComputerSheet {
                awaited,
                ..computer()
            },
        );
        run.wait(READY);
        // Nothing else happens until a key has come.
        run.press(ScreenButton::Cancel);
        assert_eq!(run.held(&["phase"]).into_string().as_deref(), Ok("options"));
        tell(&run, &computer());
        run.wait(TURN);
        run.press(ScreenButton::Left);
        run.press(ScreenButton::Extra);
        assert_eq!(
            run.player().take_computer_orders(),
            [ComputerOrder::RemoveKey(asked("jump", 0))]
        );
        // The usual keys are over the devices, going round.
        for _ in 0..2 {
            run.press(ScreenButton::Up);
        }
        run.press(ScreenButton::Confirm);
        assert_eq!(
            run.player().take_computer_orders(),
            [ComputerOrder::ResetKeys("keyboard".to_owned())]
        );
    }
}

#[test]
fn a_place_does_not_wait_for_ever() {
    for mut run in show(Some(&computer())) {
        run.press(ScreenButton::Next);
        run.press(ScreenButton::Next);
        run.press(ScreenButton::Confirm);
        assert_eq!(run.player().take_computer_orders().len(), 1);
        let awaited = Some(asked("jump", 0));
        tell(
            &run,
            &ComputerSheet {
                awaited,
                ..computer()
            },
        );
        run.wait(400);
        assert_eq!(run.player().take_computer_orders(), [ComputerOrder::KeepKeys]);
    }
}

#[test]
fn the_mouse_chooses_too() {
    for mut run in show(None) {
        run.take_sounds();
        // The page of the mods, then the first line of it.
        click(&mut run, "page", 1);
        run.wait(TURN);
        assert_eq!(run.held(&["board", "page"]).into_string().as_deref(), Ok("mods"));
        run.press(ScreenButton::Down);
        click(&mut run, "line", 0);
        assert_eq!(run.held(&["board", "line"]).as_int(), Ok(0));
        // The page of the sounds, whose usual settings are its last line.
        click(&mut run, "page", 0);
        run.wait(TURN);
        run.take_sounds();
        click(&mut run, "button", 4);
        assert_eq!(mix(&run).map(|mix| mix.music), Some(1.0));
    }
}

#[test]
fn nothing_is_drawn_again_while_nothing_changes() {
    for mut run in show(Some(&computer())) {
        let pieces = |run: &ScreenRun| -> Vec<usize> {
            run.player().read_board(|board| {
                let layers = board.layers.iter().map(Shared::lock);
                let layers = layers.filter(|layer| layer.is_visible);
                let pieces = layers.map(|layer| layer.actors.iter().map(Shared::address).collect::<Vec<_>>());
                pieces.flatten().collect()
            })
        };
        let before = pieces(&run);
        run.wait(TURN);
        assert_eq!(pieces(&run), before);
        run.press(ScreenButton::Down);
        assert_ne!(pieces(&run), before);
    }
}
