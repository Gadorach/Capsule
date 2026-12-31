use capsule_content::definition::contents::{AddedLayer, LayerPlace, LayerView, ScreenContents};

use super::free_name;

/// How far a new camera is from what it looks at.
const DISTANCE: f32 = 300.0;
/// Its field of view, in degrees.
const FIELD_OF_VIEW: f32 = 40.0;

/// The layers that something new can go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerKind {
    /// One without any camera.
    Flat,
    /// One with a camera.
    Deep,
    /// Any one.
    Any,
}

/// A camera in front of the start of the places, before the player moves it.
pub const fn free_camera() -> LayerView {
    LayerView::Free {
        eye: [0.0, 0.0, DISTANCE],
        focus: [0.0; 3],
        field_of_view: FIELD_OF_VIEW,
        roll: 0.0,
    }
}

/// Adds a layer over the others, and gives its place.
pub fn add_layer(contents: &mut ScreenContents, kind: LayerKind, title: &str) -> LayerPlace {
    let name = free_name(title, |name| contents.layers.contains_key(name));
    let layer = AddedLayer {
        view: match kind {
            LayerKind::Flat | LayerKind::Any => LayerView::Flat,
            LayerKind::Deep => free_camera(),
        },
        ..AddedLayer::default()
    };
    contents.layers.insert(name.clone(), layer);
    LayerPlace::Added(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_new_layer_has_its_own_name() {
        let mut contents = ScreenContents::default();
        let flat = add_layer(&mut contents, LayerKind::Flat, "Layer");
        let deep = add_layer(&mut contents, LayerKind::Deep, "Layer");
        assert_eq!(flat, LayerPlace::Added("Layer".to_owned()));
        assert_eq!(deep, LayerPlace::Added("Layer 2".to_owned()));
        assert_eq!(contents.layers["Layer"].view, LayerView::Flat);
        assert_eq!(contents.layers["Layer 2"].view, free_camera());
    }
}
