use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use capsule_content::asset::AssetReference;
use capsule_content::definition::common::DefinitionId;
use capsule_model::scene::SceneFile;
use capsule_model::text::{TextFile, TextToken};
use fastrand::Rng;
use glam::Vec2;
use rhai::{Dynamic, INT, Map};

use super::failure::{Outcome, failure};
use super::text_functions::filled;
use crate::battle::BattleDirection;
use crate::board::{Layer, ScreenBoard, Shared, SoundOrder, Text, Veil};
use crate::computer::{ComputerOrder, Pointer};
use crate::input::{PortNames, PortTracker, RumbleOrder, TypedText};
use crate::network::NetworkOrder;
use crate::player::{ScreenClock, ScreenRequest};
use crate::saved::{SaveSlot, SavedSlots};
use crate::shelf::{SceneShelf, SeenDefinitions, ShelfError};

/// Everything a script can reach.
#[derive(Debug)]
pub struct ScreenState {
    pub(crate) board: ScreenBoard,
    pub(crate) ports: PortTracker,
    /// What the controllers are asked to do since the last time it was read.
    pub(crate) rumbles: Vec<RumbleOrder>,
    pub(crate) request: Option<ScreenRequest>,
    pub(crate) scenes: BTreeMap<String, AssetReference>,
    /// Files of texts, by the name the script gives them.
    pub(crate) texts: BTreeMap<String, AssetReference>,
    /// What the variables of the next texts stand for.
    pub(crate) variables: BTreeMap<usize, String>,
    /// What the player does, for those who do not see the screen.
    pub(crate) told: BTreeMap<String, String>,
    pub(crate) shelf: SceneShelf,
    pub(crate) definitions: SeenDefinitions,
    /// Width and height of what its picture shows, 1 being those of what the original shows.
    pub(crate) spread: Vec2,
    /// Values of the definition of the screen.
    pub(crate) values: Dynamic,
    /// What the screen has besides its script, as the script reads it.
    pub(crate) contents: Dynamic,
    /// What the previous screen gave.
    pub(crate) arguments: Map,
    /// What happens in the battle under the screen, or nothing.
    pub(crate) battle: Dynamic,
    /// What the screen makes of that battle.
    pub(crate) direction: BattleDirection,
    /// What is being said.
    pub(crate) voices: Dynamic,
    /// What the player writes with a keyboard.
    pub(crate) typed: TypedText,
    /// What the screen is given to be opened again as it is, or nothing while it cannot be.
    pub(crate) stay: Option<Map>,
    /// What is known of the player online, or nothing.
    pub(crate) network: Dynamic,
    /// What is asked for the player to be online since the last time it was read.
    pub(crate) network_orders: Vec<NetworkOrder>,
    /// Whether the screen is told what is known of the computer of the player.
    pub(crate) watches_computer: bool,
    /// What is known of it, or nothing.
    pub(crate) computer: Dynamic,
    /// What is asked of it since the last time it was read.
    pub(crate) computer_orders: Vec<ComputerOrder>,
    /// What the player does with the mouse.
    pub(crate) pointer: Pointer,
    pub(crate) saved: SavedSlots,
    /// How long the screens have run.
    pub(crate) clock: ScreenClock,
    /// Saves the script wants written.
    pub(crate) asked_saves: BTreeSet<SaveSlot>,
    pub(crate) random: Rng,
    /// Film to show from now on.
    pub(crate) film: Option<DefinitionId>,
    /// Whether the last film has been shown to its end, or never had anything to show.
    pub(crate) is_film_over: bool,
    /// Whether something goes on once the screen closes.
    pub(crate) can_close: bool,
    /// Borgs that the player receives as soon as they are there, once each.
    pub(crate) prizes: Vec<DefinitionId>,
    /// Those who hold the controllers, when they play on their own computers.
    pub(crate) names: PortNames,
}

/// The screen does not have what its script asks for.
#[derive(Debug, thiserror::Error)]
pub(super) enum UnknownFile {
    /// No scene has this name.
    #[error("the screen has no scene named `{name}`")]
    Scene {
        /// The name.
        name: String,
    },
    /// No film has this name.
    #[error("there is no film named `{name}`")]
    Film {
        /// The name.
        name: DefinitionId,
    },
    /// No file of texts has this name.
    #[error("the screen has no texts named `{name}`")]
    Texts {
        /// The name.
        name: String,
    },
    /// The file has no text at this position.
    #[error("the texts `{name}` have no text {number} in the group {group}")]
    Text {
        /// Name of the file.
        name: String,
        /// Position of the group.
        group: INT,
        /// Position of the text in the group.
        number: INT,
    },
}

impl ScreenState {
    /// A scene of the screen, with the file it comes from.
    pub(super) fn scene(&self, name: &str) -> Outcome<(AssetReference, Arc<SceneFile>)> {
        let asset = self.scenes.get(name).ok_or_else(|| {
            failure(UnknownFile::Scene {
                name: name.to_owned(),
            })
        })?;
        let scene = self
            .shelf
            .scene(asset)
            .map_err(|error: ShelfError| failure(error))?;
        Ok((asset.clone(), scene))
    }

    /// A text of a file, its variables being replaced.
    pub(super) fn text(&self, name: &str, [group, number]: [INT; 2]) -> Outcome<Text> {
        let (asset, file) = self.text_file(name)?;
        let tokens = tokens_at(&file, [group, number]).ok_or_else(|| {
            failure(UnknownFile::Text {
                name: name.to_owned(),
                group,
                number,
            })
        })?;
        let tokens = filled(&file, tokens, &self.variables);
        Ok(self.text_of(asset, file, tokens))
    }

    /// Whether a file has a text.
    pub(super) fn has_text(&self, name: &str, place: [INT; 2]) -> Outcome<bool> {
        let (_, file) = self.text_file(name)?;
        Ok(tokens_at(&file, place).is_some())
    }

    /// Something written with the letters of a file.
    pub(super) fn written(&self, name: &str, written: &str) -> Outcome<Text> {
        let (asset, file) = self.text_file(name)?;
        let tokens = filled(&file, &file.write(written), &self.variables);
        Ok(self.text_of(asset, file, tokens))
    }

    fn text_of(&self, asset: AssetReference, file: Arc<TextFile>, tokens: Vec<TextToken>) -> Text {
        let library = self.shelf.library();
        Text {
            letter_width: library.letter_width,
            counted: library.paths.shared.as_ref().map(|shared| shared.text_length),
            ..Text::new(asset.into(), file, tokens)
        }
    }

    fn text_file(&self, name: &str) -> Outcome<(AssetReference, Arc<TextFile>)> {
        let asset = self.texts.get(name).ok_or_else(|| {
            failure(UnknownFile::Texts {
                name: name.to_owned(),
            })
        })?;
        let texts = self
            .shelf
            .texts(asset)
            .map_err(|error: ShelfError| failure(error))?;
        Ok((asset.clone(), texts))
    }

    /// Adds a layer over the others.
    pub(super) fn add_layer(&mut self) -> Shared<Layer> {
        let layer = Shared::<Layer>::default();
        self.board.layers.push(layer.clone());
        layer
    }

    pub(super) fn hear(&mut self, order: SoundOrder) {
        self.board.sounds.push(order);
    }

    pub(super) const fn cover(&mut self, veil: Veil) {
        self.board.veil = veil;
    }
}

/// A text by its group and its number, if the file has it.
fn tokens_at(file: &TextFile, place: [INT; 2]) -> Option<&Vec<TextToken>> {
    let [group, number] = place.map(|value| usize::try_from(value).ok());
    file.groups.get(group?)?.get(number?)
}
