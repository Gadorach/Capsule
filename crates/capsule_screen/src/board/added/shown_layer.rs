use capsule_content::definition::contents::LayerPlace;

use super::AddedActor;
use crate::board::{Actor, Layer, Shared};

/// A layer of a screen, with what the contents of the screen add to it.
#[derive(Debug, Clone)]
pub struct ShownLayer {
    /// Which one it is.
    pub place: LayerPlace,
    /// The layer.
    pub layer: Shared<Layer>,
    /// What is added to it, by name.
    pub(super) added: Vec<(String, AddedActor)>,
}

/// Something a layer shows.
#[derive(Debug, Clone)]
pub struct ShownActor {
    /// Its name in the contents of the screen, or nothing when the script shows it.
    pub name: Option<String>,
    /// What shows it.
    pub actor: Shared<Actor>,
}

impl ShownLayer {
    /// What the layer shows, in the order it is drawn, `actors` being what the script has put there.
    #[must_use]
    pub fn actors(&self, actors: &[Shared<Actor>]) -> Vec<ShownActor> {
        let mut shown: Vec<_> = actors
            .iter()
            .map(|actor| ShownActor {
                name: None,
                actor: actor.clone(),
            })
            .zip((0_u16..).map(f32::from))
            .collect();
        let added = self.added.iter().map(|(name, added)| {
            let actor = ShownActor {
                name: Some(name.clone()),
                actor: added.actor.clone(),
            };
            (actor, added.piece.order.unwrap_or(f32::INFINITY))
        });
        shown.extend(added);
        // What the script shows comes before what is added at the same rank.
        shown.sort_by(|(_, first), (_, second)| first.total_cmp(second));
        shown.into_iter().map(|(actor, _)| actor).collect()
    }
}
