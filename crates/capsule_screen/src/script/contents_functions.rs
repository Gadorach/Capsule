use capsule_content::definition::contents::LayerPlace;
use capsule_script::engine::DescribedFunctions as _;
use rhai::{Engine, Map};
use thiserror::Error;

use super::ScreenState;
use super::failure::{Outcome, failure};
use super::layer_functions::{LayerHandle, told_place};
use crate::board::{Actor, OwnFitting, Shared};

/// The contents of the screen do not have what its script asks for.
#[derive(Debug, Error)]
enum UnknownContents {
    /// No piece has this name.
    #[error("the contents of the screen have no piece named `{name}`")]
    Piece {
        /// The name.
        name: String,
    },
    /// No layer has this name.
    #[error("the contents of the screen have no layer named `{name}`")]
    Layer {
        /// The name.
        name: String,
    },
}

/// Gives the scripts what the screen has besides what they make.
pub(super) fn register(engine: &mut Engine) {
    engine
        .describe_get(
            "contents",
            "What the definition of the screen has besides its script: its layers, its pieces, its choices and its music.",
            |screen: &mut Shared<ScreenState>| screen.lock().contents.clone(),
        )
        .describe_fn(
            "piece",
            ["screen", "name"],
            "The piece of the contents that has a name.",
            |screen: &mut Shared<ScreenState>, name: &str| piece(screen, name),
        )
        .describe_fn(
            "has_piece",
            ["screen", "name"],
            "Whether the contents have a piece of a name.",
            |screen: &mut Shared<ScreenState>, name: &str| screen.lock().board.added.piece(name).is_some(),
        )
        .describe_fn(
            "layer",
            ["screen", "name"],
            "The layer of the contents that has a name.",
            |screen: &mut Shared<ScreenState>, name: &str| {
                let layer = screen.lock().board.added.layer(name).cloned();
                let layer = layer.ok_or_else(|| {
                    failure(UnknownContents::Layer {
                        name: name.to_owned(),
                    })
                })?;
                Outcome::Ok(LayerHandle {
                    layer,
                    screen: screen.clone(),
                    fitting: OwnFitting::default(),
                })
            },
        )
        .describe_fn(
            "seen_place",
            ["screen", "name"],
            "Where a flat layer shows the place of a piece of the contents, or nothing when its layer is not there.",
            |screen: &mut Shared<ScreenState>, name: &str| seen_place(screen, name),
        );
}

fn piece(screen: &Shared<ScreenState>, name: &str) -> Outcome<Shared<Actor>> {
    let state = screen.lock();
    let added = state.board.added.piece(name);
    let added = added.ok_or_else(|| {
        failure(UnknownContents::Piece {
            name: name.to_owned(),
        })
    })?;
    Ok(added.actor().clone())
}

/// Where a flat layer shows the place of a piece of the contents, or nothing when its layer is not there.
fn seen_place(screen: &Shared<ScreenState>, name: &str) -> Outcome<Map> {
    let place = piece(screen, name)?.lock().place();
    let state = screen.lock();
    let board = &state.board;
    let layer = board
        .added
        .piece(name)
        .and_then(|added| match &added.piece().layer {
            LayerPlace::OfScript(rank) => board.layers.get(*rank),
            LayerPlace::Added(name) => board.added.layer(name),
        });
    Ok(layer.map_or_else(Map::new, |layer| {
        let layer = layer.lock();
        told_place(layer.camera.project(place, layer.part))
    }))
}
