//! What the player reads about the pieces and the layers.

use capsule_content::asset::AssetReference;
use capsule_content::definition::contents::LayerPlace;

use crate::interface::InterfaceTexts;
use crate::screen::ScreenPiece;

/// What the player reads about a piece.
pub fn piece_label(piece: &ScreenPiece) -> String {
    match piece {
        ScreenPiece::OfFile(name) => format!("{}  {}", file_label(&name.file), name.piece),
        ScreenPiece::Added(name) => name.clone(),
    }
}

/// What the player reads about a file, or about a file in a container.
pub fn file_label(asset: &AssetReference) -> String {
    let file = &asset.file;
    match asset.entry {
        Some(entry) => format!("{file} [{entry}]"),
        None => file.to_string(),
    }
}

/// What the player reads about a layer, those of the script being counted from 1.
pub fn layer_label(place: &LayerPlace, texts: &InterfaceTexts) -> String {
    match place {
        LayerPlace::OfScript(rank) => format!("{} {}", texts.interface("layer"), rank + 1),
        LayerPlace::Added(name) => name.clone(),
    }
}
