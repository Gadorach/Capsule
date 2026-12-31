use capsule_model::edit::MovementOwner;
use capsule_model::scene::{BodyMotion, PieceAnimation, RootMotion};

/// A movement of a part.
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentMovement {
    /// Its name, if it has any.
    pub name: Option<String>,
    /// Where it comes from.
    pub owner: MovementOwner,
    /// What it does to the joints, by their position in the part, and to the surfaces.
    pub animation: PieceAnimation,
    /// How the game plays it.
    pub motion: BodyMotion,
    /// The movement of the file it started as, if it has been added as a copy of one.
    pub source: Option<MovementOwner>,
    /// Whether it has been taken away.
    pub is_removed: bool,
}

impl DocumentMovement {
    /// How the game plays a movement that nothing asks for yet.
    ///
    /// The place and the heading of a unit are not those of the root of its body.
    pub(crate) const fn unplayed(owner: MovementOwner) -> BodyMotion {
        let root = match owner {
            MovementOwner::Body(_) => RootMotion::Still,
            MovementOwner::Part { .. } => RootMotion::Whole,
        };
        BodyMotion { root, size: 1.0 }
    }
}
