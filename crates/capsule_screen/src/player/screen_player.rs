use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, MutexGuard};

use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::contents::ScreenContents;
use capsule_script::link::Linker;
use capsule_script::run::ScriptFunctions;
use fastrand::Rng;
use glam::Vec2;
use rhai::{Array, Dynamic, EvalAltResult, Map};

use super::{EditedScripts, PlayerError, ScreenClock, ScreenRequest};
use crate::battle::BattleDirection;
use crate::board::{ScreenBoard, Shared, SoundOrder};
use crate::computer::{ComputerOrder, Pointer};
use crate::input::{PortNames, PortTracker, RumbleOrder, ScreenPorts, TypedText};
use crate::network::NetworkOrder;
use crate::saved::{SaveSlot, SavedSlots};
use crate::script::{PrintedLines, ScreenEngine, ScreenState};
use crate::shelf::{OldScenes, SceneShelf, SeenDefinitions, ShelfError};

/// Function of a script that builds the screen.
const START: &str = "start";
/// Function of a script, which it can lack, that fills a picture whose shape has changed.
const FIT: &str = "fit";
/// Function of a script that makes the screen go on by one tick.
const UPDATE: &str = "update";

/// How a screen is opened.
#[derive(Debug, Clone)]
pub struct ScreenOpening {
    /// The screen.
    pub screen: DefinitionId,
    /// What it is given.
    pub arguments: Map,
    /// What happens in the battle under it, or nothing.
    pub battle: Dynamic,
    /// Buttons that are already down.
    pub held: ScreenPorts,
    /// What the player keeps, and what somebody who trades does.
    pub saved: SavedSlots,
    /// How long the screens before it have run.
    pub clock: ScreenClock,
    /// What the luck of the screen comes from.
    pub seed: u64,
    /// Width and height of what the picture shows, 1 being those of what the original shows.
    pub spread: Vec2,
    /// What replaces the scripts of the content.
    pub edited: Arc<EditedScripts>,
    /// Where its script writes for whoever makes it.
    pub printed: PrintedLines,
    /// What it has besides its script, or nothing for what its definition tells.
    pub contents: Option<ScreenContents>,
    /// Whether something goes on once it closes.
    pub can_close: bool,
    /// Borgs that the player receives as soon as they are there, once each.
    pub prizes: Vec<DefinitionId>,
    /// Those who hold the controllers, when they play on their own computers.
    pub names: PortNames,
}

impl ScreenOpening {
    /// Opens a screen with nothing to tell it.
    #[must_use]
    pub fn new(screen: DefinitionId, seed: u64) -> Self {
        Self {
            screen,
            arguments: Map::new(),
            battle: Dynamic::UNIT,
            held: ScreenPorts::default(),
            saved: SavedSlots::default(),
            clock: ScreenClock::default(),
            seed,
            spread: Vec2::ONE,
            edited: Arc::default(),
            printed: PrintedLines::default(),
            contents: None,
            can_close: false,
            prizes: Vec::new(),
            names: PortNames::default(),
        }
    }
}

/// A screen and its script.
#[derive(Debug)]
pub struct ScreenPlayer {
    id: DefinitionId,
    engine: ScreenEngine,
    script: ScriptFunctions,
    state: Shared<ScreenState>,
    memory: Dynamic,
    /// How much more than the original the picture the script has filled shows.
    fitted: Vec2,
    /// Whether the script fills a picture of another shape again.
    can_fit: bool,
}

impl ScreenPlayer {
    /// Ticks in a second.
    pub const TICK_RATE: u32 = 60;

    /// Opens a screen.
    ///
    /// # Errors
    /// Fails when the screen does not exist, or when its script is not valid or fails.
    pub fn open(shelf: &SceneShelf, opening: ScreenOpening) -> Result<Self, PlayerError> {
        let id = opening.screen;
        let Some(definition) = shelf.library().screens.get(&id) else {
            return Err(PlayerError::UnknownScreen { screen: id });
        };
        let engine = ScreenEngine::new(&opening.printed);
        let linker = Linker {
            engine: engine.compiler(),
            scripts: &shelf.library().scripts,
            edited: &opening.edited.shared,
        };
        let edited = opening.edited.screens.get(&id);
        let uses = edited.and_then(|edited| edited.uses.as_ref());
        let script = edited.and_then(|edited| edited.script.as_ref());
        let linked = linker.link(
            uses.unwrap_or(&definition.uses),
            script.unwrap_or(&definition.script),
        );
        let script = match linked {
            Ok(script) => script,
            Err(source) => return Err(PlayerError::InvalidScript { screen: id, source }),
        };
        let palette = match &definition.palette {
            None => Vec::new(),
            Some(name) => match shelf.library().palettes.get(name) {
                Some(palette) => palette.colours.clone(),
                None => {
                    return Err(PlayerError::UnknownPalette {
                        screen: id,
                        palette: name.clone(),
                    });
                }
            },
        };
        let values = match rhai::serde::to_dynamic(&definition.values) {
            Ok(values) => values.into_shared(),
            Err(source) => return Err(PlayerError::Values { screen: id, source }),
        };
        let can_fit = script.iter_functions().any(|function| function.name == FIT);
        let fitted = opening.spread;
        let state = Shared::new(ScreenState {
            board: ScreenBoard {
                palette,
                ..ScreenBoard::default()
            },
            ports: PortTracker::new(opening.held),
            rumbles: Vec::new(),
            request: None,
            scenes: definition.scenes.clone(),
            texts: definition.texts.clone(),
            variables: BTreeMap::new(),
            told: BTreeMap::new(),
            shelf: shelf.clone(),
            definitions: SeenDefinitions::new(Arc::clone(shelf.library())),
            spread: opening.spread,
            values,
            contents: Dynamic::UNIT,
            arguments: opening.arguments,
            battle: opening.battle.into_shared(),
            direction: BattleDirection::default(),
            voices: Dynamic::from_array(Array::new()).into_shared(),
            typed: TypedText::default(),
            stay: None,
            network: Dynamic::UNIT,
            network_orders: Vec::new(),
            watches_computer: false,
            computer: Dynamic::UNIT,
            computer_orders: Vec::new(),
            pointer: Pointer::default(),
            saved: opening.saved,
            clock: opening.clock,
            asked_saves: BTreeSet::new(),
            random: Rng::with_seed(opening.seed),
            film: None,
            is_film_over: false,
            can_close: opening.can_close,
            prizes: opening.prizes,
            names: opening.names,
        });
        let mut player = Self {
            id,
            script: ScriptFunctions::new(engine.compiler(), script),
            engine,
            state,
            memory: Dynamic::from_map(Map::new()),
            fitted,
            can_fit,
        };
        let contents = opening.contents.as_ref().unwrap_or(&definition.contents);
        player.describe(contents)?;
        player.call(START)?;
        Ok(player)
    }

    /// Gives the screen other contents, what is still there going on where it is.
    ///
    /// # Errors
    /// Fails when something of them cannot be shown, once the rest is.
    pub fn describe(&self, contents: &ScreenContents) -> Result<(), PlayerError> {
        let told = rhai::serde::to_dynamic(contents).map_err(|source| PlayerError::ToldContents {
            screen: self.id.clone(),
            source,
        })?;
        let mut state = self.state.lock();
        state.contents = told.into_shared();
        if let Some(background) = contents.background {
            state.board.background = background.into();
        }
        let ScreenState { board, shelf, .. } = &mut *state;
        let described = board.added.describe(contents, shelf);
        described.map_err(|source| PlayerError::Contents {
            screen: self.id.clone(),
            source,
        })
    }

    /// The screen.
    #[must_use]
    pub const fn id(&self) -> &DefinitionId {
        &self.id
    }

    /// What the script holds from one tick to the next.
    #[must_use]
    pub const fn memory(&self) -> &Dynamic {
        &self.memory
    }

    /// What the next numbers its script draws come from.
    #[must_use]
    pub fn luck(&self) -> u64 {
        self.state.lock().random.get_seed()
    }

    /// What the script knows of what is being said.
    pub fn voices(&self) -> Dynamic {
        self.state.lock().voices.clone()
    }

    /// Runs one tick, and tells what the screen asks for.
    ///
    /// # Errors
    /// Fails when the script fails, or when a borg does.
    pub fn advance(&mut self, held: ScreenPorts) -> Result<Option<ScreenRequest>, PlayerError> {
        {
            let mut state = self.state.lock();
            state.ports.advance(held);
            state.typed.advance();
            state.pointer.advance();
            state.board.advance().map_err(|source| PlayerError::Borg {
                screen: self.id.clone(),
                source: source.into(),
            })?;
            state.clock.advance();
        }
        self.follow_picture()?;
        self.call(UPDATE)?;
        let mut state = self.state.lock();
        state.board.stretch_trails();
        Ok(state.request.take())
    }

    /// Goes on after another screen, the buttons already down counting as held.
    pub fn resume(&self, held: ScreenPorts) {
        self.state.lock().ports = PortTracker::new(held);
    }

    /// Tells the screen how much more than the original its picture shows.
    pub fn fit(&self, spread: Vec2) {
        self.state.lock().spread = spread;
    }

    /// Shows the scenes that were forgotten as their files are now.
    ///
    /// # Errors
    /// Fails when a file cannot be read, or does not have what the screen shows any more.
    pub fn renew(&self, old: &OldScenes) -> Result<(), ShelfError> {
        let state = self.state.lock();
        state.board.renew(|scene| state.shelf.again(old, scene))
    }

    /// Tells the screen what happens in the battle under it.
    pub fn tell_battle(&self, battle: Dynamic) {
        self.state.lock().battle = battle.into_shared();
    }

    /// Tells the script what is being said.
    pub fn tell_voices(&self, voices: Dynamic) {
        self.state.lock().voices = voices.into_shared();
    }

    /// Whether the letters of the keyboard are for the screen.
    #[must_use]
    pub fn is_writing(&self) -> bool {
        self.state.lock().typed.is_open
    }

    /// Gives the script what the player writes, for the next tick.
    pub fn write(&self, text: &str) {
        self.state.lock().typed.write(text);
    }

    /// Tells the script what is known of the player online.
    pub fn tell_network(&self, network: Dynamic) {
        self.state.lock().network = network.into_shared();
    }

    /// Takes what the screen has asked for the player to be online since the last call.
    #[must_use]
    pub fn take_network_orders(&self) -> Vec<NetworkOrder> {
        std::mem::take(&mut self.state.lock().network_orders)
    }

    /// What the screen is given to be opened again as it is, or nothing while it cannot be.
    #[must_use]
    pub fn stay(&self) -> Option<Map> {
        self.state.lock().stay.clone()
    }

    /// Whether the screen is told what is known of the computer of the player.
    #[must_use]
    pub fn watches_computer(&self) -> bool {
        self.state.lock().watches_computer
    }

    /// Tells the script what is known of the computer of the player.
    pub fn tell_computer(&self, computer: Dynamic) {
        self.state.lock().computer = computer.into_shared();
    }

    /// Takes what the screen has asked of the computer since the last call.
    #[must_use]
    pub fn take_computer_orders(&self) -> Vec<ComputerOrder> {
        std::mem::take(&mut self.state.lock().computer_orders)
    }

    /// Tells the script where the mouse is on the picture, from -1 to 1 to the right and upwards.
    pub fn point(&self, place: Option<Vec2>) {
        self.state.lock().pointer.go_to(place);
    }

    /// Whether the main button of the mouse is for the script.
    #[must_use]
    pub fn follows_pointer(&self) -> bool {
        self.state.lock().pointer.is_followed()
    }

    /// Tells the script that the main button of the mouse is pressed or released.
    pub fn press_pointer(&self, is_down: bool) {
        self.state.lock().pointer.press(is_down);
    }

    /// What the script tells of what the player does, by names.
    #[must_use]
    pub fn told(&self) -> BTreeMap<String, String> {
        self.state.lock().told.clone()
    }

    /// What the screen makes of the battle under it.
    #[must_use]
    pub fn battle_direction(&self) -> BattleDirection {
        self.state.lock().direction
    }

    /// Takes the saves the screen has asked to write since the last call.
    #[must_use]
    pub fn take_saves(&self) -> BTreeSet<SaveSlot> {
        std::mem::take(&mut self.state.lock().asked_saves)
    }

    /// Takes the sounds asked for since the last call.
    #[must_use]
    pub fn take_sounds(&self) -> Vec<SoundOrder> {
        std::mem::take(&mut self.state.lock().board.sounds)
    }

    /// Takes the film to show from now on under what the screen shows, if one was asked for since the last call.
    #[must_use]
    pub fn take_film(&self) -> Option<DefinitionId> {
        self.state.lock().film.take()
    }

    /// Tells the screen that its film has nothing to show any more.
    pub fn end_film(&self) {
        self.state.lock().is_film_over = true;
    }

    /// Takes what the controllers are asked to do since the last call.
    #[must_use]
    pub fn take_rumbles(&self) -> Vec<RumbleOrder> {
        std::mem::take(&mut self.state.lock().rumbles)
    }

    /// Reads what the screen shows.
    pub fn read_board<T>(&self, read: impl FnOnce(&ScreenBoard) -> T) -> T {
        let state: MutexGuard<ScreenState> = self.state.lock();
        read(&state.board)
    }

    /// Lets the script fill the picture again when its shape has changed.
    fn follow_picture(&mut self) -> Result<(), PlayerError> {
        let spread = self.state.lock().spread;
        if spread == self.fitted {
            return Ok(());
        }
        self.fitted = spread;
        if self.can_fit { self.call(FIT) } else { Ok(()) }
    }

    fn call(&mut self, function: &'static str) -> Result<(), PlayerError> {
        self.engine
            .call(&mut self.script, function, &self.state, &mut self.memory)
            .map_err(|source: Box<EvalAltResult>| PlayerError::Script {
                screen: self.id.clone(),
                function,
                source,
            })
    }
}
