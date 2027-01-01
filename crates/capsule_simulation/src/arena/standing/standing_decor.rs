use capsule_content::definition::StageDecor;
use capsule_model::scene::SceneFile;
use glam::Affine3A;

use crate::contact::ConvexVolume;

/// The decorations of a stage keep their size.
const SCALE: f32 = 1.0;

/// A decoration of the stage that some strikes hit.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StandingDecor {
    pub(crate) volumes: Vec<ConvexVolume>,
}

impl StandingDecor {
    /// Places a decoration where the model of the stage has it, if something can hit it.
    pub(in crate::arena) fn new(decor: &StageDecor, model: &SceneFile) -> Option<Self> {
        let place = model.pieces.get(decor.piece)?.place();
        Self::at(decor, place)
    }

    pub(in crate::arena) fn at(decor: &StageDecor, place: Affine3A) -> Option<Self> {
        let volumes = decor.strikable.iter();
        let volumes: Vec<_> = volumes
            .map(|volume| ConvexVolume::new(volume, &place, SCALE))
            .collect();
        (!volumes.is_empty()).then_some(Self { volumes })
    }
}
