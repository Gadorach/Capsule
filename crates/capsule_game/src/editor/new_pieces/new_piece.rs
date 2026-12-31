use capsule_content::asset::{AssetReference, PictureReference};
use capsule_content::definition::common::LocalisedText;
use capsule_content::definition::contents::ShownThing;
use capsule_content::library::ContentLibrary;

use super::LayerKind;
use crate::editor::contents_panels::KnownThings;

/// How something is written unless the player chooses another way.
const TEXT_STYLE: &str = "menus";
/// What a borg does unless the player chooses something else.
const BORG_MOVEMENT: &str = "idle";

/// Something new on a screen.
#[derive(Debug, Clone, PartialEq)]
pub struct NewPiece {
    /// What its name begins with.
    pub stem: String,
    /// What it shows.
    pub shows: ShownThing,
    /// Where it goes.
    pub layer: LayerKind,
}

impl NewPiece {
    /// Something written, unless the game has no way to write.
    pub fn text(words: LocalisedText, stem: &str, things: &KnownThings) -> Option<Self> {
        let styles = || things.styles.iter().map(|(style, _)| style);
        let usual = styles().find(|style| style.as_str() == TEXT_STYLE);
        Some(Self {
            stem: stem.to_owned(),
            shows: ShownThing::Text {
                style: usual.or_else(|| styles().next())?.clone(),
                words,
            },
            layer: LayerKind::Flat,
        })
    }

    /// The first borg, unless the game has none.
    pub fn borg(library: &ContentLibrary, things: &KnownThings) -> Option<Self> {
        let (id, label) = things.borgs.first()?;
        let borg = library.borgs.get(id)?;
        let movements = || borg.clips.keys().chain(borg.sequences.keys());
        let movement = movements().find(|name| *name == BORG_MOVEMENT);
        Some(Self {
            stem: label.clone(),
            shows: ShownThing::Borg {
                borg: id.clone(),
                colour: borg.default_colour.clone(),
                movement: movement.or_else(|| movements().next())?.clone(),
                rules: library.rules.keys().next()?.clone(),
            },
            layer: LayerKind::Deep,
        })
    }

    /// A picture of the player.
    pub fn picture(file: AssetReference) -> Self {
        Self {
            stem: stem(&file),
            shows: ShownThing::Picture(file),
            layer: LayerKind::Flat,
        }
    }

    /// A piece of a file.
    pub fn piece(scene: AssetReference, piece: usize) -> Self {
        Self {
            stem: stem(&scene),
            shows: ShownThing::Piece(PictureReference { scene, piece }),
            layer: LayerKind::Any,
        }
    }
}

/// The name of a file, without its folder and its extension.
fn stem(file: &AssetReference) -> String {
    let name = file.file.as_str();
    let name = name.rsplit('/').next().unwrap_or(name);
    name.split('.').next().unwrap_or(name).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_has_the_name_of_its_file() {
        let file = AssetReference::whole("models/blue_gear.glb".to_owned().try_into().expect("a file"));
        let new = NewPiece::piece(file.clone(), 2);
        assert_eq!((new.stem.as_str(), new.layer), ("blue_gear", LayerKind::Any));
        assert_eq!(NewPiece::picture(file).layer, LayerKind::Flat);
        let nothing = KnownThings::default();
        assert_eq!(NewPiece::text(LocalisedText::default(), "Text", &nothing), None);
    }
}
