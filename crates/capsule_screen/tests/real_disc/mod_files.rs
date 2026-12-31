//! Scenes and pictures whose files come with a mod, in each format.

use std::error::Error;
use std::fs;
use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::Arc;

use capsule_content::asset::AssetReference;
use capsule_content::library::ContentLibrary;
use capsule_model::material::BlendMode;
use capsule_model::texture::TextureImage;
use capsule_screen::saved::SavedData;
use capsule_screen::shelf::SceneShelf;
use image::{ImageFormat, Rgba, RgbaImage};
use rhai::Map;

use super::screen_run::{ScreenRun, libraries_filled, shelves};

/// Files of a figure exported by a modelling program.
const FIGURE: &str = "../capsule_model/tests/files";
const MANIFEST: &str = "id = \"files\"\nname = \"Files\"\nversion = \"1.0.0\"\n";
/// Screen the scenes are added to.
const TITLE: &str = "title";
/// Compressed scene whose place a picture takes.
const NAME_OF_A_MISSION: &str = "stm00_mdl.arz";
/// Scenes of the disc a mod has under other names: an open file, a compressed one and one that is inside another.
const COPIES: [(&str, &str, Option<usize>, &str); 3] = [
    ("alone", "optn00_mdl.arc", None, "panel.arc"),
    ("compressed", NAME_OF_A_MISSION, None, "mission.arz"),
    ("held", "stff.pzz", Some(0), "logo.pzz"),
];

fn write(folder: &Path, name: &str, content: impl AsRef<[u8]>) {
    let path = folder.join("files").join(name);
    fs::create_dir_all(path.parent().expect("a folder")).expect("a folder of the tests");
    fs::write(path, content).expect("a file of the tests");
}

fn figure(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIGURE).join(name);
    fs::read(path).expect("a file of the tests")
}

/// A picture that can be seen through on its left.
fn photo() -> RgbaImage {
    RgbaImage::from_fn(6, 4, |x, y| {
        Rgba([40 * x as u8, 60 * y as u8, 200, if x < 3 { 80 } else { 255 }])
    })
}

fn png(picture: &RgbaImage) -> Vec<u8> {
    let mut content = Cursor::new(Vec::new());
    picture
        .write_to(&mut content, ImageFormat::Png)
        .expect("a picture");
    content.into_inner()
}

fn reference(file: &str, entry: Option<usize>) -> AssetReference {
    let file = file.to_owned().try_into().expect("a valid name");
    AssetReference {
        entry,
        ..AssetReference::whole(file)
    }
}

fn write_scenes(library: &ContentLibrary, folder: &Path) {
    write(folder, "mod.toml", MANIFEST);
    let mut scenes = String::from("[scenes]\n");
    for (name, file, entry, copy) in COPIES {
        let mut content = Vec::new();
        let mut source = library
            .assets
            .open(&reference(file, None).file)
            .expect("a file of the disc");
        source.read_to_end(&mut content).expect("a file of the disc");
        write(folder, &format!("assets/{copy}"), content);
        let entry = entry.map_or_else(String::new, |entry| format!(", entry = {entry}"));
        scenes += &format!("{name} = {{ file = \"{copy}\"{entry} }}\n");
    }
    write(folder, "assets/figure.fbx", figure("figure.fbx"));
    for name in ["figure.gltf", "figure.bin", "tiles.png"] {
        write(folder, &format!("assets/figure/{name}"), figure(name));
    }
    write(folder, "assets/photo.png", png(&photo()));
    scenes += "fbx = { file = \"figure.fbx\" }\ngltf = { file = \"figure/figure.gltf\" }\n";
    scenes += "photo = { file = \"photo.png\" }\n";
    write(folder, &format!("content/screens/{TITLE}.toml"), scenes);
}

#[test]
fn a_screen_has_scenes_in_every_format() {
    let copies = libraries_filled("scenes", write_scenes).into_iter();
    for (original, library) in shelves().iter().zip(copies) {
        let shelf = SceneShelf::new(Arc::new(library));
        let screen = &shelf.library().screens[&TITLE.parse().expect("a valid name")];
        let scene = |name: &str| shelf.scene(&screen.scenes[name]).expect("a scene");
        for (name, file, entry, _) in COPIES {
            let expected = original.scene(&reference(file, entry)).expect("a scene");
            assert_eq!(scene(name), expected, "{name}");
        }
        for name in ["fbx", "gltf"] {
            let figure = scene(name);
            assert_eq!(figure.pieces.len(), 2, "{name}");
            assert_eq!(figure.pieces[0].animations.len(), 1, "{name}");
        }
        let shown = scene("photo");
        assert_eq!(shown.pieces.len(), 1);
        assert_eq!(shown.model.materials[0].blend, BlendMode::Alpha);
        let picture = TextureImage::new(6, 4, photo().into_raw());
        assert_eq!(shown.picture_of(0), Some(&picture));
        ScreenRun::open(&shelf, TITLE, &SavedData::default(), Map::new()).wait(60);
    }
}

#[test]
fn a_picture_takes_the_place_of_a_file_of_the_disc() {
    let fill = |_: &ContentLibrary, folder: &Path| {
        write(folder, "mod.toml", MANIFEST);
        write(folder, &format!("assets/{NAME_OF_A_MISSION}"), png(&photo()));
    };
    for library in libraries_filled("replaced_picture", fill) {
        let shelf = SceneShelf::new(Arc::new(library));
        let scene = shelf.scene(&reference(NAME_OF_A_MISSION, None)).expect("a scene");
        let picture = scene.picture_of(0).expect("a picture");
        assert_eq!((picture.width, picture.height), (6, 4));
    }
}

/// What is told of an error, with everything that made it.
fn told(error: &dyn Error) -> String {
    let mut told = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        told += &format!(": {error}");
        cause = error.source();
    }
    told
}

#[test]
fn a_damaged_file_of_a_mod_is_named_with_its_mod() {
    let fill = |library: &ContentLibrary, folder: &Path| {
        write_scenes(library, folder);
        let model = figure("figure.fbx");
        write(folder, "assets/cut.fbx", &model[..model.len() / 2]);
        write(folder, "assets/alone.gltf", figure("figure.gltf"));
        write(folder, "assets/words.png", "words");
        write(folder, "assets/cut.png", &png(&photo())[..40]);
        write(folder, "assets/words.arz", "words");
    };
    let messages: [(&str, Option<usize>, &[&str]); 7] = [
        (
            "cut.fbx",
            None,
            &["cannot understand `cut.fbx` of the mod `files`"],
        ),
        (
            "alone.gltf",
            None,
            &[
                "cannot understand `alone.gltf` of the mod `files`",
                "no mod and no disc has the file `figure.bin`",
            ],
        ),
        (
            "words.png",
            None,
            &["cannot understand `words.png` of the mod `files`"],
        ),
        (
            "cut.png",
            None,
            &["cannot understand `cut.png` of the mod `files`"],
        ),
        (
            "words.arz",
            None,
            &["cannot expand `words.arz` of the mod `files`"],
        ),
        ("logo.pzz", None, &["`logo.pzz` of the mod `files`", "`entry`"]),
        ("logo.pzz", Some(99), &["`logo.pzz` of the mod `files`", "99"]),
    ];
    for library in libraries_filled("damaged_files", fill) {
        let shelf = SceneShelf::new(Arc::new(library));
        for (file, entry, parts) in messages {
            let error = shelf.scene(&reference(file, entry)).expect_err("a damaged file");
            let told = told(&error);
            assert!(parts.iter().all(|part| told.contains(part)), "{told}");
        }
    }
}
