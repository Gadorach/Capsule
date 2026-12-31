//! What marks the units of a battle for the one who plays.

use std::sync::Arc;

use capsule_content::definition::ScreenDefinition;
use capsule_content::definition::common::DefinitionId;
use capsule_screen::player::ScreenOpening;
use capsule_screen::saved::SavedData;
use capsule_screen::shelf::SceneShelf;
use rhai::Dynamic;

use super::screen_run::{ScreenRun, libraries, script_value};

/// The screen the pieces come from.
const BATTLE: &str = "versus_battle";
/// The pieces that show an ally the player aims at, and the small frame around an ally.
const MARK: usize = 55;
const FRAME: usize = 56;
/// The pieces that show an enemy in reach, then the same for an ally, and the bar of its hit points.
const REACHED: usize = 48;
const REACHED_BY_ALLY: usize = 53;
const BAR: usize = 81;
/// The script of a screen that only shows the marks of the first view.
const MARKS: &str = "
    fn start(screen) {
        let settings = screen.definitions(\"tables\").battle_panel;
        let layer = panel_layer(screen, #{ scene: \"panel_one\", field_of_view: settings.field_of_view, lights: [] });
        let marks = panel_reticle(settings.reticle, [0.0, 0.0, 1.0, 1.0], \"panel_one\");
        this.marks = new_battle_reticle(marks, settings.field_of_view, layer);
    }

    fn update(screen) { this.marks.reticle_update(screen, 0, true); }
";

/// A name of the library.
fn name(text: &str) -> DefinitionId {
    text.parse().expect("a valid name")
}

/// A player, two allies and an opponent, with what the player and the second ally do besides standing there.
fn battle(player: &str, ally: &str) -> Dynamic {
    script_value(&format!(
        "
        let usual = #{{
            team: 0, is_there: true, is_defeated: false, is_safe: false, helps_allies: false, target: (),
            thing: (),
            target_gap: 0.0, stance: \"standing\", ranges: #{{ near: 100.0, shot: 500.0, aid: 500.0 }},
            health: 1.0, maximum_health: 1.0, commander: (),
        }};
        let marks = [[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [0.0, 0.0]];
        let units = [usual + {player}, usual, usual + {ally}, usual + #{{ team: 1 }}];
        for aimed in 0..units.len() {{
            units[aimed].aimed_by = [];
            for position in 0..units.len() {{
                let unit = units[position];
                if unit.target == aimed && unit.is_there && !unit.is_defeated {{
                    units[aimed].aimed_by.push(position);
                }}
            }}
        }}
        #{{ units: units, seats: [#{{ unit: 0, roots: marks, aims: marks }}] }}
        "
    ))
}

/// How many of a piece the player sees.
fn shown(shelf: &SceneShelf, battle: Dynamic, piece: usize) -> usize {
    let opening = ScreenOpening {
        battle,
        saved: SavedData::default().into(),
        ..ScreenOpening::new(name("marks"), 1)
    };
    let mut run = ScreenRun::begin(shelf, opening);
    run.wait(1);
    run.visible_pieces(piece)
}

/// What each disc needs to show the marks alone.
fn shelves() -> impl Iterator<Item = SceneShelf> {
    libraries().into_iter().map(|mut library| {
        let screen = ScreenDefinition {
            script: MARKS.to_owned(),
            ..library.screens[&name(BATTLE)].clone()
        };
        library.screens.insert(name("marks"), screen);
        SceneShelf::new(Arc::new(library))
    })
}

#[test]
fn an_ally_has_no_frame_while_the_others_only_follow_it() {
    for shelf in shelves() {
        // What the player does, what the second ally does, and how many allies have a frame.
        let cases = [
            ("#{}", "#{}", 2),
            ("#{ target: 3 }", "#{ target: 3 }", 2),
            ("#{ target: 1 }", "#{}", 1),
            ("#{}", "#{ target: 1 }", 1),
            ("#{ target: 1, helps_allies: true }", "#{}", 2),
            ("#{ target: 1 }", "#{ target: 1, helps_allies: true }", 2),
            ("#{ helps_allies: true }", "#{ target: 1 }", 1),
            ("#{}", "#{ target: 1, is_defeated: true }", 1),
            ("#{ target: 1 }", "#{ is_there: false }", 0),
        ];
        for (player, ally, frames) in cases {
            let framed = shown(&shelf, battle(player, ally), FRAME);
            assert_eq!(framed, frames, "{player} {ally}");
        }
        assert_eq!(shown(&shelf, battle("#{ target: 1 }", "#{}"), MARK), 1);
        assert_eq!(shown(&shelf, battle("#{ target: 3 }", "#{}"), MARK), 0);
    }
}

#[test]
fn what_an_enemy_has_shot_is_marked_with_its_own_hit_points() {
    let thing = |health: f32| {
        format!("#{{ thing: #{{ number: 7, team: 1, health: {health:.1}, maximum_health: 50.0 }} }}")
    };
    let friend = "#{ thing: #{ number: 7, team: 0, health: 50.0, maximum_health: 50.0 } }";
    for shelf in shelves() {
        assert_eq!(shown(&shelf, battle(&thing(50.0), "#{}"), REACHED), 1);
        assert_eq!(shown(&shelf, battle("#{}", &thing(50.0)), REACHED_BY_ALLY), 1);
        assert_eq!(shown(&shelf, battle("#{}", friend), REACHED_BY_ALLY), 0);
        // What is left lies over what is lost, and only that is seen once nothing is left.
        assert_eq!(shown(&shelf, battle(&thing(50.0), "#{}"), BAR), 2);
        assert_eq!(shown(&shelf, battle(&thing(0.0), "#{}"), BAR), 1);
        assert_eq!(shown(&shelf, battle("#{}", "#{}"), BAR), 0);
    }
}
