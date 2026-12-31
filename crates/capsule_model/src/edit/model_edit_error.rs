use thiserror::Error;

use super::{MovementOwner, SurfaceEditError, TrackEditError};

/// Why changes do not fit a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum ModelEditError {
    /// A surface that is changed is not in the model.
    #[error("the changes are for a model that has a surface {surface}")]
    MissingSurface {
        /// The surface.
        surface: usize,
    },
    /// A surface that is changed is not the one of the model.
    #[error("the changes are for another model: the surface {surface} is not the same")]
    OtherSurface {
        /// The surface.
        surface: usize,
    },
    /// The changes of a surface do not fit it.
    #[error("the changes of the surface {surface} do not fit it")]
    Surface {
        /// The surface.
        surface: usize,
        /// The failure.
        #[source]
        source: SurfaceEditError,
    },
    /// A surface is in a part that the model does not have.
    #[error("the changes are for a model that has a part {part}")]
    MissingPart {
        /// The part.
        part: usize,
    },
    /// A surface is carried by a joint that its part does not have.
    #[error("the changes are for a model whose part {part} has a joint {joint}")]
    MissingJoint {
        /// The part.
        part: usize,
        /// The joint.
        joint: usize,
    },
    /// A surface has a material that the model does not have.
    #[error("the changes are for a model that has a material {material}")]
    MissingMaterial {
        /// The material.
        material: usize,
    },
    /// A material that is changed does not show as many images as it did.
    #[error("the changes are for another model: the material {material} is not the same")]
    OtherMaterial {
        /// The material.
        material: usize,
    },
    /// An image that is changed or shown is not in the model.
    #[error("the changes are for a model that has an image {image}")]
    MissingImage {
        /// The image.
        image: usize,
    },
    /// The joints of a part that is changed are not those of the model.
    #[error("the changes are for another model: the joints of the part {part} are not the same")]
    OtherJoints {
        /// The part.
        part: usize,
    },
    /// A joint does not come after the one it follows.
    #[error("the joint {joint} of the part {part} cannot follow one that comes after it")]
    WrongParent {
        /// The part.
        part: usize,
        /// The joint.
        joint: usize,
    },
    /// A movement that is changed is not in the file.
    #[error("the changes are for a model that has a movement {movement}")]
    MissingMovement {
        /// The movement.
        movement: MovementOwner,
    },
    /// A movement that is changed is not the one of the file.
    #[error("the changes are for another model: the movement {movement} is not the same")]
    OtherMovement {
        /// The movement.
        movement: MovementOwner,
    },
    /// The changes of a movement do not fit it.
    #[error("the changes of the movement {movement} do not fit it")]
    Movement {
        /// The movement.
        movement: MovementOwner,
        /// The failure.
        #[source]
        source: TrackEditError,
    },
    /// The triangles of the surfaces that are added are missing.
    #[error("{count} surfaces are added, and {found} have triangles")]
    MissingTriangles {
        /// How many surfaces are added.
        count: usize,
        /// How many have triangles.
        found: usize,
    },
}
