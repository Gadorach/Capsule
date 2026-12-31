use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{AddedChoice, AddedLayer, AddedPiece, ScreenGoal};
use crate::definition::audio::SoundName;

/// What a screen has besides what its script makes.
///
/// The layers, the pieces and the background are there before the script starts, and are no business of its own.
/// The rest is for the script to read, as the one that every screen without any other shares does.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScreenContents {
    /// Colour behind the layers, until the script chooses another one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<[f32; 3]>,
    /// The music.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub music: Option<SoundName>,
    /// What going back does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back: Option<ScreenGoal>,
    /// The layers, by their names.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub layers: BTreeMap<String, AddedLayer>,
    /// The pieces, by their names.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub pieces: BTreeMap<String, AddedPiece>,
    /// What the player can choose, by its name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub choices: BTreeMap<String, AddedChoice>,
}

impl ScreenContents {
    /// Whether the screen has nothing more than its script.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::definition::contents::{LayerPlace, LayerView, ShownThing};
    use crate::layer::typed_text;

    const WRITTEN: &str = r#"
music = 24
back = "close"

[layers.front]
order = 1.5

[layers.world]
view = { free = { eye = [0, 0, 100], focus = [0, 0, 0], field_of_view = 40 } }

[pieces.gear]
layer = 0
shows = { piece = { scene = { file = "title.arc" }, piece = 3 } }

[pieces.label]
layer = "front"
order = 2
shows = { text = { style = "titles", words = { en = "Hello" } } }
place = [100, -50, 0]

[pieces.around]
layer = 0
follows = "gear"
shows = { ring = { style = "menus", words = { en = "Hello" }, radius = 80, gap = 12, inside = [[0, 0, 255], [0, 0, 0]] } }

[choices.hello]
piece = "label"
goal = { open = { screen = "garage", arguments = { from = "hello" } } }

[choices.turning]
piece = "gear"
ring = "around"
label = "label"
turn = 2.5
ring_turn = -1
goal = "close"
"#;

    #[test]
    fn the_contents_of_a_screen_are_written_by_name() {
        let contents: ScreenContents = typed_text(WRITTEN).expect("valid contents");
        assert_eq!(contents.music, Some(SoundName::Number(24)));
        assert_eq!(contents.back, Some(ScreenGoal::Close));
        assert_eq!(contents.layers["front"].order, Some(1.5));
        assert_eq!(contents.layers["front"].view, LayerView::Flat);
        assert!(matches!(contents.layers["world"].view, LayerView::Free { .. }));
        assert_eq!(contents.pieces["gear"].layer, LayerPlace::OfScript(0));
        let label = &contents.pieces["label"];
        assert_eq!(label.layer, LayerPlace::Added("front".to_owned()));
        assert!(matches!(label.shows, ShownThing::Text { .. }));
        assert_eq!((label.opacity, label.turn), (1.0, None));
        let goal = contents.choices["hello"].goal.screen();
        assert_eq!(goal.map(|screen| screen.as_str()), Some("garage"));
        assert_eq!(contents.pieces["around"].follows.as_deref(), Some("gear"));
        assert_eq!(label.follows, None);
        let ShownThing::Ring(around) = &contents.pieces["around"].shows else {
            panic!("the words go around a ring");
        };
        let shape = around.shape();
        assert_eq!((shape.radius, shape.gap), (80, 12));
        assert_eq!(
            (shape.outside, shape.inside),
            ([[u8::MAX; 3]; 2], [[0, 0, 255], [0; 3]])
        );
        let alone = &contents.choices["hello"];
        assert_eq!((&alone.ring, &alone.label), (&None, &None));
        assert_eq!((alone.turn, alone.ring_turn), (0.0, 0.0));
        let turning = &contents.choices["turning"];
        assert_eq!(turning.ring.as_deref(), Some("around"));
        assert_eq!(turning.label.as_deref(), Some("label"));
        assert_eq!((turning.turn, turning.ring_turn), (2.5, -1.0));
        let written = toml::to_string_pretty(&contents).expect("a text");
        assert_eq!(
            typed_text::<ScreenContents>(&written).expect("the same"),
            contents
        );
    }

    #[test]
    fn a_screen_without_contents_has_nothing_to_write() {
        assert!(ScreenContents::default().is_empty());
        assert_eq!(toml::to_string(&ScreenContents::default()).as_deref(), Ok(""));
        assert!(typed_text::<ScreenContents>("[pieces.gear]\nlayer = 0").is_err());
    }
}
