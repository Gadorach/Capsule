use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_content::definition::contents::{AddedLayer, LayerPlace, LayerView, ScreenContents};
use capsule_model::scene::SceneFile;
use glam::Vec3;

use super::{AddedActor, ContentsError, ShownLayer};
use crate::board::{Actor, Layer, LayerCamera, Shared};
use crate::shelf::{SceneShelf, ShelfError};

/// What the contents of a screen put on it.
#[derive(Debug, Default)]
pub struct AddedBoard {
    layers: BTreeMap<String, (AddedLayer, Shared<Layer>)>,
    pieces: BTreeMap<String, AddedActor>,
}

impl AddedBoard {
    /// Shows other contents, what is still there going on where it is.
    ///
    /// # Errors
    /// Fails when something of them cannot be shown, once the rest is.
    pub(crate) fn describe(
        &mut self,
        contents: &ScreenContents,
        shelf: &SceneShelf,
    ) -> Result<(), ContentsError> {
        let layers = contents
            .layers
            .iter()
            .map(|(name, layer)| self.describe_layer(name, layer, shelf));
        let layers = layers.collect::<Vec<_>>();
        self.layers.retain(|name, _| contents.layers.contains_key(name));
        let pieces = contents.pieces.iter().map(|(name, piece)| {
            match self.pieces.get_mut(name) {
                Some(known) if known.piece == *piece => {}
                Some(known) if known.piece.shows == piece.shows => known.change(piece),
                _ => {
                    self.pieces.remove(name);
                    self.pieces
                        .insert(name.clone(), AddedActor::new(name, piece, shelf)?);
                }
            }
            Ok(())
        });
        let pieces = pieces.collect::<Vec<_>>();
        self.pieces.retain(|name, _| contents.pieces.contains_key(name));
        self.go_along();
        layers.into_iter().chain(pieces).collect()
    }

    /// Puts the pieces that follow others where those are.
    fn go_along(&mut self) {
        let origins = self.pieces.values().map(|added| self.origin(added));
        let origins = origins.collect::<Vec<_>>();
        for (added, origin) in self.pieces.values_mut().zip(origins) {
            added.go_along(origin);
        }
    }

    /// The place of the piece that another one follows, which can follow a third one.
    ///
    /// There is none when that piece is not there, or when the pieces follow each other in a circle.
    fn origin(&self, added: &AddedActor) -> Option<Vec3> {
        let followed = |added: &AddedActor| self.pieces.get(added.piece.follows.as_deref()?);
        let mut origin = Vec3::ZERO;
        let mut current = followed(added)?;
        for _ in 0..self.pieces.len() {
            let next = followed(current);
            origin += match (current.piece.place, next) {
                (Some(place), _) => place.into(),
                (None, Some(_)) => Vec3::ZERO,
                (None, None) => current.actor.lock().rest_translation(),
            };
            let Some(next) = next else {
                return Some(origin);
            };
            current = next;
        }
        None
    }

    fn describe_layer(
        &mut self,
        name: &str,
        layer: &AddedLayer,
        shelf: &SceneShelf,
    ) -> Result<(), ContentsError> {
        if self.layers.get(name).is_some_and(|(known, _)| known == layer) {
            return Ok(());
        }
        let failure = |source: ShelfError| ContentsError::Layer {
            layer: name.to_owned(),
            source: Box::new(source),
        };
        let camera = camera(&layer.view, shelf).map_err(failure)?;
        let lights = layer.lights.as_ref().map(|lights| shelf.scene(lights));
        let lights = lights.transpose().map_err(failure)?;
        let (known, shown) = self.layers.entry(name.to_owned()).or_default();
        known.clone_from(layer);
        let mut shown = shown.lock();
        shown.camera = camera;
        shown.lights = lights;
        Ok(())
    }

    /// A piece of the contents, by its name.
    #[must_use]
    pub fn piece(&self, name: &str) -> Option<&AddedActor> {
        self.pieces.get(name)
    }

    /// A layer of the contents, by its name.
    #[must_use]
    pub fn layer(&self, name: &str) -> Option<&Shared<Layer>> {
        self.layers.get(name).map(|(_, layer)| layer)
    }

    /// The layers it has.
    pub(in crate::board) fn layers(&self) -> impl Iterator<Item = &Shared<Layer>> {
        self.layers.values().map(|(_, layer)| layer)
    }

    /// What shows its pieces.
    pub(in crate::board) fn actors(&self) -> impl Iterator<Item = &Shared<Actor>> {
        self.pieces.values().map(|added| &added.actor)
    }

    /// Its layers among those of the script, each one with its own pieces, in the order they are drawn.
    pub(in crate::board) fn among(&self, layers: &[Shared<Layer>]) -> Vec<ShownLayer> {
        let shown = |place: LayerPlace, layer: &Shared<Layer>| {
            let added = self.pieces.iter().filter(|(_, added)| added.piece.layer == place);
            let added = added.map(|(name, added)| (name.clone(), added.clone()));
            ShownLayer {
                added: added.collect(),
                layer: layer.clone(),
                place,
            }
        };
        let own = layers.iter().zip(0_u16..);
        let own = own.map(|(layer, rank)| {
            let place = LayerPlace::OfScript(usize::from(rank));
            (shown(place, layer), f32::from(rank))
        });
        let added = self.layers.iter().map(|(name, (description, layer))| {
            let place = LayerPlace::Added(name.clone());
            (shown(place, layer), description.order.unwrap_or(f32::INFINITY))
        });
        let mut ranked: Vec<_> = own.chain(added).collect();
        // The layers of the script come before those that are added at the same rank.
        ranked.sort_by(|(_, first), (_, second)| first.total_cmp(second));
        ranked.into_iter().map(|(layer, _)| layer).collect()
    }
}

/// Where a layer of the contents is seen from.
fn camera(view: &LayerView, shelf: &SceneShelf) -> Result<LayerCamera, ShelfError> {
    Ok(match view {
        LayerView::Flat => LayerCamera::Flat,
        LayerView::Scene {
            scene,
            movement,
            frame,
            field_of_view,
        } => {
            let scene: Arc<SceneFile> = shelf.scene(scene)?;
            LayerCamera::Scene {
                scene,
                animation: *movement,
                frame: *frame,
                field_of_view: *field_of_view,
                shift: Vec3::ZERO,
            }
        }
        LayerView::Free {
            eye,
            focus,
            field_of_view,
            roll,
        } => LayerCamera::Free {
            eye: (*eye).into(),
            focus: (*focus).into(),
            field_of_view: *field_of_view,
            roll: *roll,
        },
    })
}
