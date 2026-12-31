use std::convert::Infallible;
use std::sync::Arc;

use capsule_content::definition::LetterColour;
use capsule_model::scene::SceneFile;
use capsule_simulation::battle::BattleError;
use glam::Vec3;

use super::added::{AddedBoard, ShownLayer};
use super::{Actor, Layer, LayerCamera, PictureEcho, Shared, SoundOrder, Veil};
use crate::shelf::ShelfError;

/// Everything a screen shows and makes hear.
#[derive(Debug, Default)]
pub struct ScreenBoard {
    /// Colour behind the layers.
    pub background: Vec3,
    /// The layers of the script, in the order they are drawn.
    pub layers: Vec<Shared<Layer>>,
    /// What is there besides what the script makes.
    pub added: AddedBoard,
    /// Colours of the letters.
    pub palette: Vec<LetterColour>,
    /// The previous picture over the layers, if it is shown again.
    pub echo: Option<PictureEcho>,
    /// Colour over everything.
    pub veil: Veil,
    /// Sounds asked for since they were last taken.
    pub sounds: Vec<SoundOrder>,
}

impl ScreenBoard {
    /// Every layer, in the order they are drawn.
    #[must_use]
    pub fn shown_layers(&self) -> Vec<ShownLayer> {
        self.added.among(&self.layers)
    }

    /// Does something with everything that shows a piece.
    fn each_actor<E>(&self, mut act: impl FnMut(&mut Actor) -> Result<(), E>) -> Result<(), E> {
        for layer in &self.layers {
            for actor in &layer.lock().actors {
                act(&mut actor.lock())?;
            }
        }
        self.added.actors().try_for_each(|actor| act(&mut actor.lock()))
    }

    /// Puts other scenes in the place of some of them, `again` giving what takes the place of one, if anything does.
    ///
    /// # Errors
    /// Fails when a scene cannot be made.
    pub(crate) fn renew(
        &self,
        again: impl Fn(&Arc<SceneFile>) -> Result<Option<Arc<SceneFile>>, ShelfError>,
    ) -> Result<(), ShelfError> {
        let renew = |scene: &mut Arc<SceneFile>| {
            if let Some(new) = again(scene)? {
                *scene = new;
            }
            Ok::<_, ShelfError>(())
        };
        for layer in self.layers.iter().chain(self.added.layers()) {
            let mut layer = layer.lock();
            let Layer {
                camera, lights, haze, ..
            } = &mut *layer;
            for scene in lights.iter_mut().chain(haze) {
                renew(scene)?;
            }
            if let LayerCamera::Scene { scene, .. } = camera {
                renew(scene)?;
            }
        }
        self.each_actor(|actor| renew(&mut actor.scene))
    }

    /// Makes the movements go on by one tick, and the borgs act.
    ///
    /// # Errors
    /// Fails when a script of a borg fails.
    pub(crate) fn advance(&mut self) -> Result<(), BattleError> {
        self.veil.advance();
        self.each_actor(Actor::advance)
    }

    /// Lets the trails follow what leaves them, once the tick has put the actors where they are.
    pub(crate) fn stretch_trails(&self) {
        let Ok(()) = self.each_actor(|actor| {
            actor.stretch();
            Ok::<_, Infallible>(())
        });
    }
}
