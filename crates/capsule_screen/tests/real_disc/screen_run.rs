//! What every test of a screen starts from.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

use capsule_content::library::{ContentLibrary, ContentPaths};
use capsule_content::modification::{CarriedModification, ContentChoices};
use capsule_screen::board::{Actor, KeptPiece, ModelSource, Shared, SoundOrder};
use capsule_screen::input::{ScreenButton, ScreenButtons, ScreenInput, ScreenPorts};
use capsule_screen::player::{ScreenOpening, ScreenPlayer, ScreenRequest};
use capsule_screen::saved::{SavedData, SavedSlots};
use capsule_screen::shelf::SceneShelf;
use capsule_simulation::battle::ShownBorg;
use glam::{Vec2, Vec3};
use rhai::{Dynamic, Engine, Map};

const DISCS_VARIABLE: &str = "CAPSULE_TEST_DISCS";
/// Folder to read the content from, instead of the one of the repository.
const ROOT_VARIABLE: &str = "CAPSULE_TEST_ROOT";
/// Language the player reads, the discs that have several of them using their first one otherwise.
const LANGUAGE_VARIABLE: &str = "CAPSULE_TEST_LANGUAGE";

static SHELVES: LazyLock<Vec<SceneShelf>> =
    LazyLock::new(|| shelves_with("none", &ContentChoices::default()));

/// Loads every disc.
pub fn libraries() -> Vec<ContentLibrary> {
    libraries_with("none", &ContentChoices::default())
}

/// Loads every disc with the mods of a folder of the repository and the choices of a player.
pub fn libraries_with(modifications: &str, choices: &ContentChoices) -> Vec<ContentLibrary> {
    let modifications = root().join(modifications);
    let discs = discs().into_iter();
    discs
        .map(|disc| load(disc, &modifications, choices, read_languages()))
        .collect()
}

/// Loads every disc with the mods of a folder that is filled from the same disc without any mod.
///
/// The folder is made again each time, under the names of the test and of the disc.
pub fn libraries_filled(test: &str, fill: impl Fn(&ContentLibrary, &Path)) -> Vec<ContentLibrary> {
    let fill_and_load = |(number, disc): (usize, PathBuf)| {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(test)
            .join(disc.file_stem().expect("a disc is a file"));
        if folder.exists() {
            fs::remove_dir_all(&folder).expect("a folder of the tests");
        }
        fill(shelves()[number].library(), &folder);
        load(disc, &folder, &ContentChoices::default(), read_languages())
    };
    discs().into_iter().enumerate().map(fill_and_load).collect()
}

fn root() -> PathBuf {
    std::env::var_os(ROOT_VARIABLE).map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
        PathBuf::from,
    )
}

fn discs() -> Vec<PathBuf> {
    let discs = std::env::var_os(DISCS_VARIABLE).unwrap_or_default();
    let discs = std::env::split_paths(&discs);
    discs.filter(|disc| !disc.as_os_str().is_empty()).collect()
}

fn read_languages() -> Vec<String> {
    std::env::var(LANGUAGE_VARIABLE).into_iter().collect()
}

fn load(
    disc: PathBuf,
    modifications: &Path,
    choices: &ContentChoices,
    languages: Vec<String>,
) -> ContentLibrary {
    let paths = ContentPaths {
        content: root().join("content"),
        modifications: vec![modifications.to_owned()],
        disc,
        languages,
        choices: choices.clone(),
        shared: None,
        carried: Vec::new(),
    };
    ContentLibrary::load(&paths).expect("the disc is supported")
}

/// The scenes of every disc with the mods of a folder of the repository and the choices of a player.
pub fn shelves_with(modifications: &str, choices: &ContentChoices) -> Vec<SceneShelf> {
    let libraries = libraries_with(modifications, choices).into_iter();
    libraries
        .map(|library| SceneShelf::new(Arc::new(library)))
        .collect()
}

/// The scenes of every disc with a mod that is only in memory.
pub fn shelves_carrying(prize: &Arc<CarriedModification>) -> Vec<SceneShelf> {
    let carrying = shelves().iter().map(|shelf| {
        let paths = ContentPaths {
            carried: vec![Arc::clone(prize)],
            ..shelf.library().paths.clone()
        };
        let library = ContentLibrary::load(&paths).expect("a mod in memory is usable");
        SceneShelf::new(Arc::new(library))
    });
    carrying.collect()
}

/// The same scenes for a player who reads a language, which a disc may not have.
pub fn shelves_read_in(language: &str, modifications: &str, choices: &ContentChoices) -> Vec<SceneShelf> {
    let modifications = root().join(modifications);
    let libraries = discs()
        .into_iter()
        .map(|disc| load(disc, &modifications, choices, vec![language.to_owned()]));
    libraries
        .map(|library| SceneShelf::new(Arc::new(library)))
        .collect()
}

/// The scenes of every disc, without any mod.
pub fn shelves() -> &'static [SceneShelf] {
    &SHELVES
}

/// A value written as in a script.
pub fn script_value(written: &str) -> Dynamic {
    Engine::new().eval(written).expect("a valid value")
}

/// What a player keeps, with one part written as in a script.
pub fn saved_with(name: &str, written: &str) -> SavedData {
    let saved = SavedData::default();
    saved.set(name.to_owned(), script_value(written));
    saved
}

/// A screen that is played without being drawn.
pub struct ScreenRun {
    player: ScreenPlayer,
    /// What the player keeps.
    pub saved: SavedData,
    /// What somebody who trades with the player keeps.
    pub guest: SavedData,
    /// The last thing the screen has asked for.
    pub request: Option<ScreenRequest>,
}

impl ScreenRun {
    /// Opens a screen for a player alone.
    pub fn open(shelf: &SceneShelf, screen: &str, saved: &SavedData, arguments: Map) -> Self {
        Self::open_with_guest(shelf, screen, saved.clone().into(), arguments)
    }

    /// Opens a screen for the player and somebody who trades.
    pub fn open_with_guest(shelf: &SceneShelf, screen: &str, saved: SavedSlots, arguments: Map) -> Self {
        let screen = screen.parse().expect("a valid name");
        Self::begin(
            shelf,
            ScreenOpening {
                arguments,
                saved,
                ..ScreenOpening::new(screen, 1)
            },
        )
    }

    /// Opens a screen as the game does.
    pub fn begin(shelf: &SceneShelf, opening: ScreenOpening) -> Self {
        let saved = opening.saved.clone();
        Self {
            player: ScreenPlayer::open(shelf, opening).unwrap_or_else(|error| panic!("{error:?}")),
            saved: saved.player.chosen(),
            guest: saved.guest,
            request: None,
        }
    }

    /// Runs some ticks with some buttons down and the stick tilted.
    pub fn hold(&mut self, ticks: usize, buttons: &[ScreenButton], stick: Vec2) {
        let input = ScreenInput {
            stick,
            ..ScreenButtons::from_iter(buttons.iter().copied()).into()
        };
        self.play(ticks, ScreenPorts::new([Some(input), None, None, None]));
    }

    /// Runs some ticks with what several players do.
    pub fn play(&mut self, ticks: usize, ports: ScreenPorts) {
        for _ in 0..ticks {
            let request = self
                .player
                .advance(ports)
                .unwrap_or_else(|error| panic!("{error:?}"));
            self.request = request.or(self.request.take());
        }
    }

    /// Takes what the screen has asked to hear.
    pub fn take_sounds(&self) -> Vec<SoundOrder> {
        self.player.take_sounds()
    }

    /// Lets some ticks go.
    pub fn wait(&mut self, ticks: usize) {
        self.hold(ticks, &[], Vec2::ZERO);
    }

    /// Presses a button for one tick, then lets it go.
    pub fn press(&mut self, button: ScreenButton) {
        self.hold(1, &[button], Vec2::ZERO);
        self.wait(1);
    }

    /// The screen itself.
    pub const fn player(&self) -> &ScreenPlayer {
        &self.player
    }

    /// What the script holds.
    pub const fn memory(&self) -> &Dynamic {
        self.player.memory()
    }

    /// Changes how much more than the original its picture shows.
    pub fn fit(&self, spread: Vec2) {
        self.player.fit(spread);
    }

    /// Everything that is seen, by its name, with its place and its size.
    pub fn seen(&self) -> Vec<(String, Vec<f32>)> {
        self.player.read_board(|board| {
            let layers = board.layers.iter().map(Shared::lock).enumerate();
            let layers = layers.filter(|(_, layer)| layer.is_visible);
            let seen = layers.flat_map(|(number, layer)| {
                let actors = layer.actors.iter().map(Shared::lock);
                let actors = actors.filter(|actor| actor.is_shown() && actor.opacity > 0.0);
                let actors = actors.map(|actor| {
                    let name = format!(
                        "{number}: piece {} of {:?}, {:?}",
                        actor.piece, actor.source, actor.fitting
                    );
                    let size = actor.scale.unwrap_or(Vec3::ONE) * actor.zoom;
                    (name, [actor.place().to_array(), size.to_array()].concat())
                });
                let texts = layer
                    .texts
                    .iter()
                    .map(Shared::lock)
                    .filter(|text| text.is_visible);
                let texts = texts.map(|text| {
                    let name = format!("{number}: text {:?}, {:?}", text.tokens, text.fitting);
                    (name, [text.place.to_array().as_slice(), &[text.size]].concat())
                });
                actors.chain(texts).collect::<Vec<_>>()
            });
            seen.collect()
        })
    }

    /// Number of the parts of pictures it shows.
    pub fn cut_pictures(&self) -> usize {
        self.count_visible(|actor| is_cut(&actor.source))
    }

    /// Something its script remembers, by the names that lead to it.
    pub fn held(&self, names: &[&str]) -> Dynamic {
        names.iter().fold(self.memory().flatten_clone(), |value, name| {
            value.cast::<Map>()[*name].flatten_clone()
        })
    }

    /// How much a piece of a file it shows is turned around itself, in degrees.
    pub fn spin_of(&self, file: &str, piece: usize) -> Option<Vec3> {
        self.player.read_board(|board| {
            board.layers.iter().find_map(|layer| {
                let layer = layer.lock();
                let mut actors = layer.actors.iter().map(Shared::lock);
                actors.find_map(|actor| {
                    let is_asked = actor.piece == piece && actor.source.to_string().contains(file);
                    (actor.is_visible && is_asked).then_some(actor.spin)
                })
            })
        })
    }

    /// How many times it shows a piece of its scenes.
    pub fn visible_pieces(&self, piece: usize) -> usize {
        self.count_visible(|actor| actor.piece == piece)
    }

    /// Whether something is where a joint of a borg is, given by its slot.
    pub fn has_something_at(&self, slot: usize) -> bool {
        self.player.read_board(|board| {
            let actors = board.layers.iter().flat_map(|layer| {
                let layer = layer.lock();
                let actors = layer.actors.iter().map(|actor| Actor::clone(&actor.lock()));
                actors.collect::<Vec<_>>()
            });
            let actors: Vec<_> = actors.filter(|actor| actor.is_visible).collect();
            let mut joints = actors.iter().filter_map(|actor| {
                let joint = actor.joint_in_slot(slot).filter(|joint| *joint != slot)?;
                Some(actor.pose().joints[joint].translation.into())
            });
            joints.any(|joint: Vec3| {
                let mut places = actors.iter().filter_map(|actor| actor.translation);
                places.any(|place| place.distance(joint) < 0.01)
            })
        })
    }

    /// Whether it shows a text of so many lines at a height.
    pub fn shows_lines(&self, lines: usize, height: f32) -> bool {
        self.player.read_board(|board| {
            board.layers.iter().any(|layer| {
                let layer = layer.lock();
                let mut texts = layer.texts.iter().map(Shared::lock);
                texts.any(|text| text.is_visible && text.line_count() == lines && text.place.y == height)
            })
        })
    }

    /// How far to the right its texts go, in the units of a flat layer.
    pub fn end_of_texts(&self) -> f32 {
        self.player.read_board(|board| {
            let texts = board.layers.iter().flat_map(|layer| layer.lock().texts.clone());
            let texts = texts
                .map(|text| text.lock().clone())
                .filter(|text| text.is_visible);
            let ends = texts.map(|text| text.place.x + text.width() * text.advance);
            ends.fold(0.0, f32::max)
        })
    }

    /// The colours of the letters of its texts, one after the other.
    pub fn letter_colours(&self) -> Vec<usize> {
        self.player.read_board(|board| {
            let texts = board.layers.iter().flat_map(|layer| layer.lock().texts.clone());
            let letters = texts.flat_map(|text| text.lock().letters().collect::<Vec<_>>());
            letters.map(|letter| letter.colour).collect()
        })
    }

    /// Number of the ribbons that things leave behind them.
    pub fn ribbons(&self) -> usize {
        self.count_visible(|actor| {
            let trail = actor.trail.as_ref();
            trail.is_some_and(|trail| !trail.vertices().is_empty())
        })
    }

    /// Number of the pieces that are drawn as early as the opaque ones although something is seen through them.
    pub fn early_pieces(&self) -> usize {
        self.count_visible(|actor| actor.is_early)
    }

    /// Reads the first borg it shows, which acts as in a battle.
    pub fn read_borg<Read>(&self, read: impl FnOnce(&ShownBorg) -> Read) -> Option<Read> {
        self.player
            .read_board(|board| {
                board.layers.iter().find_map(|layer| {
                    let layer = layer.lock();
                    layer.actors.iter().find_map(|actor| actor.lock().borg.clone())
                })
            })
            .map(|borg| read(&borg.lock()))
    }

    /// Reads the borgs it lets see, which act as in a battle.
    pub fn read_visible_borgs<Read>(&self, read: impl Fn(&ShownBorg) -> Read) -> Vec<Read> {
        self.player.read_board(|board| {
            let borgs = board.layers.iter().flat_map(|layer| {
                let layer = layer.lock();
                let actors = layer
                    .actors
                    .iter()
                    .map(Shared::lock)
                    .filter(|actor| actor.is_visible);
                actors
                    .filter_map(|actor| actor.of_borg(&read))
                    .collect::<Vec<_>>()
            });
            borgs.collect()
        })
    }

    fn count_visible(&self, is_counted: impl Fn(&Actor) -> bool) -> usize {
        self.player.read_board(|board| {
            let layers = board.layers.iter().map(|layer| {
                let layer = layer.lock();
                let actors = layer.actors.iter().map(Shared::lock);
                actors
                    .filter(|actor| actor.is_visible && is_counted(actor))
                    .count()
            });
            layers.sum()
        })
    }
}

const fn is_cut(source: &ModelSource) -> bool {
    matches!(
        source,
        ModelSource::Kept {
            piece: KeptPiece::Area { .. },
            ..
        }
    )
}
