use std::sync::Arc;

use capsule_content::definition::PieceRetouch;
use capsule_content::definition::common::DefinitionId;
use capsule_render::model::ModelResource;
use capsule_screen::board::added::ShownActor;
use capsule_screen::board::{Actor, ModelSource};

use crate::portrait::PortraitStudio;
use crate::screen::ScreenModels;
use crate::screen::changes::{PictureName, Retouches};

/// What it takes to read what a screen shows.
#[derive(Debug, Clone, Copy)]
pub struct Reading<'a> {
    /// The screen.
    pub screen: &'a DefinitionId,
    /// What gives the models.
    pub models: &'a ScreenModels,
    /// The pieces that are not shown as the scripts tell.
    pub retouches: &'a Retouches,
    /// What makes the pictures that take the place of the icons of the borgs, if any do.
    pub portraits: Option<&'a PortraitStudio>,
}

impl Reading<'_> {
    /// What takes the place of an actor that is the icon of a borg, once it is made.
    ///
    /// An icon the player has just given another picture to stays as it is.
    pub(super) fn portrait(&self, actor: &Actor) -> Option<Arc<ModelResource>> {
        let studio = self.portraits?;
        let ModelSource::File(file) = &actor.source else {
            return None;
        };
        if !studio.has(file, actor.piece) {
            return None;
        }
        let position = actor.scene.picture_position(actor.piece)?;
        let name = PictureName {
            file: file.clone(),
            position,
        };
        if self.models.changes().pictures.get(&name).is_some() {
            return None;
        }
        studio.portrait(file, actor.piece, &actor.scene)
    }

    /// What changes in the way an actor is shown, those of the contents of the screen being as these tell.
    pub(super) fn retouch(&self, shown: &ShownActor, actor: &Actor) -> PieceRetouch {
        let named = actor.source.piece_of_file(actor.piece);
        let named = named.filter(|_| shown.name.is_none());
        named.map_or(PieceRetouch::NONE, |(file, piece)| {
            self.retouches.on(self.screen, file, piece)
        })
    }
}
