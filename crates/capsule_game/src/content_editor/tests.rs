//! Shows, changes and writes what the discs of the tests have.

use std::fs;
use std::path::{Path, PathBuf};

use capsule_authoring::bench::{BenchChange, NewDefinition};
use capsule_content::definition::DefinitionKind;
use capsule_content::definition::form::{FileSort, FormDefinition, FormFile, FormNames};
use capsule_content::layer::DefinitionKey;
use capsule_content::library::ContentLibrary;
use capsule_content::modification::{ContentChoices, ModificationRole};
use egui::{Context, Pos2, RawInput, Rect, vec2};
use toml::{Table, Value};

use super::ContentQuestion;
use super::choices::{ChoiceShelf, ValueNames};
use super::fields::{FormAnswer, FormView};
use super::opened::{DraftCheck, OpenedContent};
use crate::editor::EditedMod;
use crate::interface::InterfaceTexts;
use crate::tested_discs::{discs, library, library_with};
use crate::tested_prize::{PRIZE, carrying, gift, prize};

/// Name of the mod that receives what the tests make.
const MOD: &str = "Mine";
const MOD_ID: &str = "mine";
/// One definition out of these many is shown with every page of its form, when there are many of them.
const SAMPLED: usize = 7;
const FEW: usize = 40;

/// An empty folder of the tests for the mods.
fn mods_folder(test: &str, disc: &Path) -> PathBuf {
    let folder = std::env::temp_dir()
        .join("capsule tests")
        .join(test)
        .join(disc.file_stem().expect("a disc is a file"));
    if folder.exists() {
        fs::remove_dir_all(&folder).expect("a folder of the tests");
    }
    fs::create_dir_all(&folder).expect("a folder of the tests");
    folder
}

fn open(library: &ContentLibrary, mods: &Path) -> OpenedContent {
    let modification = EditedMod::named(MOD, mods, &library.modifications).expect("a mod");
    OpenedContent::read(&library.paths, modification).expect("the definitions go together")
}

/// The definitions of a mod and what tells how they are shown.
struct Shown<'a> {
    opened: &'a OpenedContent,
    library: &'a ContentLibrary,
    texts: InterfaceTexts,
    shelf: ChoiceShelf,
}

impl<'a> Shown<'a> {
    fn new(opened: &'a OpenedContent, library: &'a ContentLibrary) -> Self {
        Self {
            opened,
            library,
            texts: InterfaceTexts::new(library.texts.clone(), vec!["fr".to_owned()]),
            shelf: ChoiceShelf::default(),
        }
    }

    fn view(&self) -> FormView<'_> {
        FormView {
            names: ValueNames {
                bench: &self.opened.bench,
                forms: &self.library.forms,
                texts: &self.texts,
                shelf: &self.shelf,
                library: self.library,
            },
            knowledge: &self.opened.knowledge,
            watched: &[],
            heard: None,
        }
    }

    fn form(&self, kind: DefinitionKind) -> &FormDefinition {
        let mut forms = self.library.forms.values();
        forms.find(|form| form.kind == Some(kind)).expect("a form")
    }
}

fn key(kind: DefinitionKind, id: &str) -> DefinitionKey {
    DefinitionKey {
        kind,
        id: id.parse().expect("a name"),
    }
}

#[test]
fn looking_at_a_definition_changes_nothing() {
    for disc in discs() {
        let library = library(&disc).expect("the disc is supported");
        let opened = open(&library, &mods_folder("shown definitions", &disc));
        let shown = Shown::new(&opened, &library);
        let context = Context::default();
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0))),
            ..RawInput::default()
        };
        for form in library.forms.values() {
            let Some(kind) = form.kind else {
                continue;
            };
            let keys: Vec<_> = opened.bench.keys().filter(|key| key.kind == kind).collect();
            let step = if keys.len() > FEW { SAMPLED } else { 1 };
            for key in keys.into_iter().step_by(step) {
                let mut answer = FormAnswer::default();
                let mut output = context.run_ui(input.clone(), |ui| {
                    let view = shown.view();
                    for page in &form.pages {
                        view.show_page(ui, key, page, &mut answer);
                    }
                });
                output.textures_delta.clear();
                assert_eq!(answer.changes, [], "{key}");
            }
        }
    }
}

#[test]
fn the_fields_name_what_they_can_have() {
    for disc in discs() {
        let library = library(&disc).expect("the disc is supported");
        let opened = open(&library, &mods_folder("choices", &disc));
        let shown = Shown::new(&opened, &library);
        let names = shown.view().names;
        let mission = key(DefinitionKind::Mission, "mission_002");
        let table = opened.bench.table(&mission).expect("a mission");
        let label = |field: &str, value: Value| {
            let mut fields = shown.form(mission.kind).every_field();
            let field = fields
                .find(|known| known.at.to_string() == field)
                .expect("a field");
            let choices = names.choices(Some(field), None, table).expect("choices");
            let mut same = choices.iter().filter(|choice| choice.value == value);
            let label = same.next().map(|choice| choice.label.clone());
            assert_eq!(same.count(), 0, "{value} is there several times");
            label
        };
        // What a definition gives as its number, what a list of the game has, and what the form tells.
        let kakeru = &library.commanders[&key(DefinitionKind::Commander, "commander_01").id].name;
        assert_eq!(
            label("opponents", 1.into()).as_deref(),
            kakeru.in_languages(["fr"])
        );
        assert_eq!(label("opponents", 0.into()).as_deref(), Some("Personne"));
        let place = label("place", 0.into()).expect("the map has this place");
        assert!(place.parse::<i64>().is_err(), "{place}");
        assert_eq!(label("stars", 2.into()).as_deref(), Some("Suicide"));
        assert_eq!(label("opponents", "nobody".into()), None);
    }
}

#[test]
fn definitions_that_are_read_again_are_checked_again() {
    for disc in discs() {
        let mods = mods_folder("definitions read again", &disc);
        let game = library(&disc).expect("the disc is supported");
        let mut check = DraftCheck::default();
        let key = key(DefinitionKind::Commander, "own_commander");
        let mut is_there = |opened: &OpenedContent| {
            check.start_again();
            let library = check.settle(&opened.bench, &opened.modification, &game.paths);
            let library = library.expect("the game takes them");
            library.tables.definitions().contains_key(&key)
        };
        assert!(!is_there(&open(&game, &mods)));

        let mut opened = open(&game, &mods);
        let new = NewDefinition {
            key: key.clone(),
            base: Some("commander_01".parse().expect("a name")),
            names: Table::new(),
        };
        let changes = new.changes(&opened.bench, None);
        opened.bench.apply(&changes).expect("a definition");
        opened.save().expect("the files of the mod");
        assert!(is_there(&open(&game, &mods)));
    }
}

#[test]
fn what_the_game_refuses_is_told_with_the_names_of_the_forms() {
    for disc in discs() {
        let mods = mods_folder("refused definitions", &disc);
        let game = library(&disc).expect("the disc is supported");
        let told = |kind, id, place: &str, value: Value| {
            let mut opened = open(&game, &mods);
            let change = BenchChange::Set {
                key: key(kind, id),
                place: place.parse().expect("a place"),
                value,
            };
            opened.bench.apply(&[change]).expect("a place of the definition");
            let mut check = DraftCheck::default();
            assert!(
                check
                    .settle(&opened.bench, &opened.modification, &game.paths)
                    .is_none()
            );
            let problem = check.problem().expect("a definition is refused");
            assert_eq!(problem.key, Some(key(kind, id)));
            problem.told(Shown::new(&opened, &game).view().names)
        };
        let nothing = Value::from("");
        let refused = told(DefinitionKind::Stage, "st00", "model.file", nothing);
        assert_eq!(refused, "Chambre, Modèle > Fichier : valeur refusée");
        let unknown = Value::from("nobody");
        let missing = told(DefinitionKind::Mission, "mission_002", "battle.stage", unknown);
        assert!(missing.ends_with(" : nobody n'existe pas"), "{missing}");
    }
}

#[test]
fn the_game_reads_what_the_editor_writes() {
    for disc in discs() {
        let mods = mods_folder("written definitions", &disc);
        let game = library(&disc).expect("the disc is supported");
        let mut opened = open(&game, &mods);
        let kinds = [
            (key(DefinitionKind::Borg, "own_borg"), "pl0615"),
            (key(DefinitionKind::Commander, "own_commander"), "commander_01"),
            (key(DefinitionKind::Mission, "own_mission"), "mission_005"),
        ];
        for (key, base) in &kinds {
            let forms = Shown::new(&opened, &game);
            let changes = NewDefinition {
                key: key.clone(),
                base: Some(base.parse().expect("a name")),
                names: Table::from_iter([("fr".to_owned(), Value::from("À moi"))]),
            }
            .changes(&opened.bench, forms.form(key.kind).start.as_ref());
            opened.bench.apply(&changes).expect("a definition");
        }

        let photo = mods.join("photo.png");
        image::RgbaImage::new(4, 4).save(&photo).expect("a picture");
        let (commander, _) = &kinds[1];
        let value = "scene = { file = '{file}' }\npiece = 0"
            .parse::<Table>()
            .expect("a table");
        let question = ContentQuestion {
            key: commander.clone(),
            place: "versus".parse().expect("a place"),
            file: FormFile {
                sort: FileSort::Picture,
                value: value.into(),
            },
            without: vec!["like".to_owned()],
        };
        opened.bring(&question, &photo).expect("a file of the player");
        opened.save().expect("the files of the mod");
        assert!(opened.bench.is_saved());

        // The mod is there once it is read again, with the same things.
        assert_eq!(open(&game, &mods).bench.draft(), opened.bench.draft());
        let library = library_with(&disc, &mods, ContentChoices::default()).expect("the game takes them");
        for (key, _) in &kinds {
            let name = library
                .modifications
                .loaded
                .iter()
                .filter(|known| known.role == ModificationRole::Added)
                .map(|known| known.manifest.id.as_str());
            assert_eq!(name.collect::<Vec<_>>(), [MOD_ID]);
            assert!(open(&library, &mods).bench.table(key).is_some(), "{key}");
        }
        let borg = &library.borgs[&kinds[0].0.id];
        assert_eq!(borg.name.in_languages(["fr"]), Some("À moi"));
        let commander = &library.commanders[&kinds[1].0.id];
        assert_eq!((&commander.like, commander.number), (&None, None));
        let file = commander.values["versus"]["scene"]["file"].as_str();
        assert_eq!(file, Some("commanders/own_commander_versus.png"));
        let copy = mods
            .join(MOD_ID)
            .join("assets/commanders/own_commander_versus.png");
        assert!(copy.is_file());
        assert!(library.missions.contains_key(&kinds[2].0.id));
    }
}

/// The colour that a name of a zone tells, from its red, its green and its blue.
fn is_named(name: &str, [red, green, blue]: [f32; 3]) -> bool {
    match name {
        // The usual colour is white on the ground and cream on the edge.
        "zone_0" => red >= green && green >= blue && blue > 0.5,
        "zone_1" => blue > green && green > red,
        "zone_2" => blue > green && red > green,
        "zone_3" => red > 2.0 * blue && green > 2.0 * blue,
        "zone_4" => green > 2.0 * red && green > 2.0 * blue,
        "zone_5" => red > green && green > blue,
        name => panic!("{name} has no colour"),
    }
}

#[test]
fn the_colours_of_a_zone_of_the_map_are_those_of_its_model() {
    for disc in discs() {
        let library = library(&disc).expect("the disc is supported");
        let opened = open(&library, &mods_folder("zone colours", &disc));
        let shelf = ChoiceShelf::default();
        let forms = library.forms.values();
        let mut fields = forms.flat_map(FormDefinition::every_field);
        let field = fields
            .find(|field| !field.seen_on.is_empty())
            .expect("a field that has colours");
        let mission = key(DefinitionKind::Mission, "mission_005");
        for form in &field.seen_on {
            let mut wrong = Vec::new();
            let campaign = form.of.key(FormNames::of(&mission.id)).expect("a name");
            let campaign = opened.bench.table(&campaign).expect("the campaign");
            let zones = form.pieces.read(campaign).and_then(Value::as_array);
            let zones = 0..zones.expect("the zones").len();
            // Some of the zones have no edge.
            let seen: Vec<_> = zones.filter_map(|zone| form.seen(campaign, zone)).collect();
            assert!(!seen.is_empty(), "{}", form.name);
            for piece in seen {
                let colours = shelf.colours(&piece, &library).expect("the zone has colours");
                for (choice, colour) in field.choices.iter().zip(&colours.colours) {
                    let name = choice.name.as_deref().expect("a name");
                    if !is_named(name, *colour) {
                        wrong.push((piece.piece, name, *colour));
                    }
                }
            }
            assert_eq!(wrong, [], "{}", form.name);
        }
    }
}

#[test]
fn a_mod_can_complete_what_everybody_has_from_the_server() {
    for disc in discs() {
        let mods = mods_folder("changes of a gift", &disc);
        let borgs = mods.join(MOD_ID).join("content/borgs");
        fs::create_dir_all(&borgs).expect("a folder of the tests");
        fs::write(borgs.join(format!("{PRIZE}.toml")), "name = { en = 'MINE' }").expect("a file");
        let game = library(&disc).expect("the disc is supported");
        let given = carrying(&game, &[gift()]);
        let opened = open(&given, &mods);
        let mut check = DraftCheck::default();
        let tried = check.settle(&opened.bench, &opened.modification, &given.paths);
        let key = key(DefinitionKind::Borg, PRIZE);
        let borg = &tried.expect("the game takes it").tables.definitions()[&key];
        assert_eq!(borg.table["name"]["en"].as_str(), Some("MINE"));

        // What only some players have stays out of the editor.
        let won = carrying(&game, &[prize()]);
        let opened = open(&won, &mods);
        let mut check = DraftCheck::default();
        let tried = check.settle(&opened.bench, &opened.modification, &won.paths);
        assert!(tried.is_none());
    }
}
