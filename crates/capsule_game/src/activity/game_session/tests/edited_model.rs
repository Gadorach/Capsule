//! The editor of the models, used with the keyboard, and what the game shows of its changes.

use std::fs;
use std::path::{Path, PathBuf};

use capsule_content::asset::ChangedFiles;
use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_content::modification::ContentChoices;
use capsule_model::mesh::Mesh;
use egui::{Context, Event, Key, Modifiers, Pos2, RawInput, Rect, Vec2};

use super::played_session::PlayedSession;
use crate::battle::{BattleSetup, OPPONENT_TEAM, PLAYER_TEAM, UnitChoice};
use crate::editor::EditedMod;
use crate::interface::InterfaceTexts;
use crate::model_editor::{ModelEditor, ModelEditorView};
use crate::tested_discs::{discs, library_with};

/// Width and height of the window, in points.
const WINDOW: Vec2 = Vec2::new(1280.0, 720.0);
/// The borg that is changed, and the screen of the garage that shows it.
const BORG: &str = "pl0615";
const SHEET: &str = "borg_sheet";
/// How many times larger its surfaces become, as it is typed, and the least that tells it is seen.
const TYPED_SCALE: &str = "3";
const LEAST_GROWTH: f32 = 2.0;

/// The editor, which writes into the mods of a folder.
struct EditedModel<'a> {
    editor: ModelEditor,
    context: Context,
    view: ModelEditorView<'a>,
}

impl<'a> EditedModel<'a> {
    fn open(view: ModelEditorView<'a>) -> Self {
        let mut editor = ModelEditor::new(view.library, view.texts);
        assert!(editor.go_to(&BORG.to_owned().into(), &view));
        let mut edited = Self {
            editor,
            context: Context::default(),
            view,
        };
        edited.show(Vec::new());
        edited
    }

    /// Draws the editor once, with what the player does.
    fn show(&mut self, events: Vec<Event>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, WINDOW)),
            events,
            ..RawInput::default()
        };
        let (editor, view) = (&mut self.editor, &self.view);
        let mut shown = self.context.run_ui(input, |ui| {
            editor.show(ui, view);
        });
        // Nothing draws the pictures of the panels.
        shown.textures_delta.clear();
    }

    fn press(&mut self, modifiers: Modifiers, key: Key) {
        self.show(vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]);
    }

    /// Makes every surface larger, then writes it.
    fn enlarge(&mut self) {
        self.show(vec![Event::PointerMoved(Pos2::new(600.0, 300.0))]);
        self.press(Modifiers::NONE, Key::A);
        self.press(Modifiers::NONE, Key::S);
        self.show(vec![Event::Text(TYPED_SCALE.to_owned())]);
        self.press(Modifiers::NONE, Key::Enter);
        self.press(Modifiers::COMMAND, Key::S);
    }
}

/// How tall the body of a borg is.
fn height<'a>(meshes: impl IntoIterator<Item = &'a Mesh>) -> f32 {
    let body = meshes.into_iter().filter(|mesh| mesh.part == 0);
    let heights = body.flat_map(|mesh| mesh.vertices.iter().map(|vertex| vertex.position.y));
    let [low, high] = heights.fold([f32::MAX, f32::MIN], |[low, high], height| {
        [low.min(height), high.max(height)]
    });
    high - low
}

fn read(disc: &Path, mods: &Path) -> ContentLibrary {
    library_with(disc, mods, ContentChoices::default()).expect("the content")
}

/// A battle between two borgs of the same kind.
fn battle(library: &ContentLibrary) -> BattleSetup {
    let borg = || BORG.parse::<DefinitionId>().expect("an identifier");
    BattleSetup {
        units: vec![
            UnitChoice::new(borg(), PLAYER_TEAM),
            UnitChoice::new(borg(), OPPONENT_TEAM),
        ],
        ..BattleSetup::first(library).expect("a battle")
    }
}

/// How tall the borg is in the battle that is there.
fn height_in_battle(game: &PlayedSession) -> f32 {
    let view = game.view().expect("the battle");
    let model = view.player().and_then(|player| view.model(player));
    height(&model.expect("the model of the borg").meshes)
}

/// How tall the borg of some files is on its sheet in the garage, which is opened over what is there.
fn height_on_sheet(game: &mut PlayedSession, files: &ChangedFiles) -> f32 {
    let sheet = format!(
        r#"#{{
            thing: #{{ number: 1, borg: "{BORG}", colour: "normal", level: 0, experience: 0 }},
            is_crystal: false,
            is_owner: true,
        }}"#
    );
    game.open_with(SHEET, &sheet).expect("the sheet of the borg");
    shown_height(game, files)
}

/// How tall the borg is on the sheet that is there.
fn shown_height(game: &mut PlayedSession, files: &ChangedFiles) -> f32 {
    let screen = game.session_mut().screen().expect("the sheet");
    let scenes = screen.scenes_of(files);
    assert!(!scenes.is_empty(), "the sheet shows no borg");
    height(scenes.iter().flat_map(|scene| &scene.model.meshes))
}

#[test]
fn an_edited_borg_is_seen_at_once_and_the_next_time_in_the_battle_and_in_the_garage() {
    for (number, disc) in discs().into_iter().enumerate() {
        let folder = format!("capsule_edited_model_{}_{number}", std::process::id());
        let folder: PathBuf = std::env::temp_dir().join(folder);
        let library = read(&disc, &folder);
        let texts = InterfaceTexts::new(library.texts.clone(), Vec::new());
        let setup = battle(&library);
        let mut game = PlayedSession::chosen(library, setup).expect("a battle");
        let before = height_in_battle(&game);
        let models = game.models();
        let edited_library = std::sync::Arc::clone(game.session_mut().library());
        let receiver = EditedMod::named("Own models", &folder, &edited_library.modifications).expect("a mod");
        let mut edited = EditedModel::open(ModelEditorView {
            library: &edited_library,
            texts: &texts,
            models: &models,
            mods: &folder,
            receiver: &receiver,
        });
        assert!(edited.editor.changed().is_empty());
        edited.enlarge();
        assert!(!edited.editor.changed().is_empty(), "nothing is written");

        let grows = |now: f32| now > LEAST_GROWTH * before;
        assert!(!grows(height_in_battle(&game)));
        let changed = edited.editor.changed().clone();
        game.session_mut().renew_models(&changed).expect("a valid model");
        assert!(grows(height_in_battle(&game)), "the battle has the old borg");
        assert!(
            grows(height_on_sheet(&mut game, &changed)),
            "the garage has the old borg"
        );

        let library = read(&disc, &folder);
        let setup = battle(&library);
        let mut again = PlayedSession::chosen(library, setup).expect("a battle");
        assert!(grows(height_in_battle(&again)), "the battle has the old borg");
        assert!(
            grows(height_on_sheet(&mut again, &changed)),
            "the garage has the old borg"
        );

        // What is undone and written goes back to the disc, on the screen that is there too.
        edited.press(Modifiers::COMMAND, Key::Z);
        edited.press(Modifiers::COMMAND, Key::S);
        let changed = edited.editor.changed().clone();
        game.session_mut().renew_models(&changed).expect("a valid model");
        assert!(
            !grows(shown_height(&mut game, &changed)),
            "the garage has the changed borg"
        );
        let library = read(&disc, &folder);
        let borg: DefinitionId = BORG.parse().expect("an identifier");
        let asset = &library.borgs[&borg].appearances["normal"];
        assert_eq!(library.assets.edits(asset).expect("no change"), []);
        fs::remove_dir_all(&folder).expect("a folder that can be removed");
    }
}
