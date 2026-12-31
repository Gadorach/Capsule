//! A commander that a mod brings is seen everywhere, whatever the mod tells of how it looks.

use std::collections::BTreeSet;
use std::fs;
use std::io::Cursor;
use std::path::Path;

use capsule_content::library::ContentLibrary;
use capsule_screen::input::ScreenButton;
use capsule_screen::player::ScreenRequest;
use capsule_screen::shelf::SceneShelf;
use image::{ImageFormat, RgbaImage};
use rhai::Map;

use super::screen_run::{ScreenRun, libraries_filled, saved_with, script_value};

const MANIFEST: &str = "id = \"people\"\nname = \"People\"\nversion = \"1.0.0\"\n";
/// Who tells nothing, who is like somebody of the disc, and who has its own pictures.
const PEOPLE: [(&str, &str); 3] = [
    ("nobody_known", ""),
    ("double", "like = \"commander_02\"\n"),
    (
        "painted",
        r#"
        face = { scene = "story", piece = 124, picture = { scene = { file = "face.png" }, piece = 0 } }
        portrait = { scene = "story", piece = 111, picture = { scene = { file = "portrait.png" }, piece = 0 } }
        figure = { scene = { file = "figure.png" }, piece = 0 }
        versus = { scene = { file = "versus.png" }, piece = 0 }
        speaking = { scene = "face_01", piece = 0, picture = { scene = { file = "speaking.png" }, piece = 0 } }
        "#,
    ),
];
const PICTURES: [&str; 5] = ["face", "portrait", "figure", "versus", "speaking"];
const CAMPAIGN: &str = "campaign";
/// Ticks between two buttons, and those the player goes on for, at most.
const BEAT: usize = 10;
const LONGEST: usize = 6000;
const BEGUN: &str = r#"#{
    name: "AB",
    battles: 3,
    level: 0,
    is_begun: true,
    is_over: false,
    awaits_garage: false,
    energy: 1500,
    energy_limit: 1500,
    builds_force: true,
    joined: ["nobody_known", "double", "painted"],
    place: 8,
    previous: 0,
    home: 0,
    open: [0, 8],
    missions: #{
        mission_005: #{ is_open: true, is_done: false, wins: 0, losses: 0, tries: 0, opens_in: 0, closes_after: 0, ticks_open: 1, ticks_done: 0 },
    },
    owned: [#{ number: 1, borg: "pl0615", colour: "normal", level: 2, experience: 40, is_new: false }],
    next_number: 2,
    forces: [#{ name: "A", units: [1] }],
    force: 0,
}"#;

fn write(folder: &Path, name: &str, content: impl AsRef<[u8]>) {
    let path = folder.join("people").join(name);
    fs::create_dir_all(path.parent().expect("a folder")).expect("a folder of the tests");
    fs::write(path, content).expect("a file of the tests");
}

fn fill(_: &ContentLibrary, folder: &Path) {
    write(folder, "mod.toml", MANIFEST);
    for name in PICTURES {
        let mut picture = Cursor::new(Vec::new());
        RgbaImage::new(8, 8)
            .write_to(&mut picture, ImageFormat::Png)
            .expect("a picture");
        write(folder, &format!("assets/{name}.png"), picture.into_inner());
    }
    for (name, look) in PEOPLE {
        let commander = format!("squads = [[\"pl0100\"]]\nname = {{ en = \"{name}\" }}\n{look}");
        write(folder, &format!("content/commanders/{name}.toml"), commander);
        let mission = format!(
            r#"
            based_on = "mission_002"
            opponents = ["{name}", 0]
            before = [
                {{ act = "show", seat = 0, figure = 0 }},
                {{ act = "show", seat = 1, figure = "{name}" }},
                {{ act = "voice", speaker = "{name}", clip = 0 }},
                {{ act = "say", seat = 1, text = {{ en = "Fight!" }} }},
            ]

            [[battle.teams]]
            has_energy = true
            commanders = [{{ is_player = true }}]

            [[battle.teams]]
            has_energy = true
            commanders = [{{ commander = "{name}", squad = [{{ borg = "pl0100" }}] }}]
            "#
        );
        write(folder, &format!("content/missions/{name}.toml"), mission);
    }
}

fn shelves(test: &str) -> Vec<SceneShelf> {
    let libraries = libraries_filled(test, fill).into_iter();
    libraries.map(|library| SceneShelf::new(library.into())).collect()
}

/// The pictures of the mod that somebody sees.
#[derive(Default)]
struct Seen(BTreeSet<&'static str>);

impl Seen {
    fn look(&mut self, run: &ScreenRun) {
        let seen = run.seen();
        let is_seen = |name: &str| {
            seen.iter()
                .any(|(source, _)| source.contains(&format!("{name}.png")))
        };
        self.0.extend(PICTURES.into_iter().filter(|name| is_seen(name)));
    }

    /// Goes on until the screen asks for something else.
    fn follow(&mut self, run: &mut ScreenRun) -> ScreenRequest {
        for _ in 0..LONGEST / BEAT {
            if let Some(request) = run.request.take() {
                return request;
            }
            run.press(ScreenButton::Confirm);
            run.wait(BEAT);
            self.look(run);
        }
        panic!("the screen asks for nothing");
    }
}

fn open(shelf: &SceneShelf, screen: &str, arguments: Map) -> ScreenRun {
    ScreenRun::open(shelf, screen, &saved_with(CAMPAIGN, BEGUN), arguments)
}

/// Everything from the mission of somebody to its battle.
fn fought(shelf: &SceneShelf, name: &str) -> Seen {
    let mut seen = Seen::default();
    let arguments = format!(r#"#{{ mode: "look", mission: "{name}", scene: "before", from: 0 }}"#);
    let mut run = open(shelf, CAMPAIGN, script_value(&arguments).cast());
    loop {
        match seen.follow(&mut run) {
            ScreenRequest::Open { screen, arguments } => {
                run = ScreenRun::open(shelf, screen.as_str(), &run.saved, arguments);
            }
            ScreenRequest::Fight { plan, .. } => {
                let opponent = &plan.teams[1].commanders[0].commander;
                assert_eq!(opponent.as_ref().map(|id| id.as_str()), Some(name));
                return seen;
            }
            other => panic!("another request: {other:?}"),
        }
    }
}

#[test]
fn everybody_can_be_fought() {
    for shelf in shelves("people_fought") {
        for (name, _) in PEOPLE {
            let seen = fought(&shelf, name);
            let own = if name == "painted" {
                &["face", "figure", "versus"][..]
            } else {
                &[]
            };
            assert_eq!(seen.0, own.iter().copied().collect(), "{name}");
        }
    }
}

#[test]
fn everybody_can_be_chosen_as_an_ally() {
    for shelf in shelves("people_chosen") {
        let arguments = script_value(r#"#{ mode: "back", mission: "mission_005", music: 5 }"#).cast();
        let mut run = open(&shelf, CAMPAIGN, arguments);
        let mut seen = Seen::default();
        for _ in PEOPLE {
            run.wait(120);
            seen.look(&run);
            run.press(ScreenButton::Right);
        }
        // The one who is chosen is in the bubbles of the mission too.
        assert_eq!(seen.0, BTreeSet::from(["face", "portrait"]));
    }
}
