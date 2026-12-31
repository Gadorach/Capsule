use std::collections::HashMap;
use std::sync::Arc;

use capsule_model::edit::MovementOwner;
use capsule_model::interchange::SceneNames;

use crate::document::{DocumentMovement, ModelDocument};

impl ModelDocument {
    /// What the modelling programs call what the model is made of, the joints being those of every part in a row.
    ///
    /// What the player has given no name to has the one of its position, by which it is found again in a file.
    #[must_use]
    pub fn names(&self) -> SceneNames {
        let named = |name: &Option<String>, usual: String| name.clone().unwrap_or(usual);
        let parts = self.parts.iter().enumerate();
        let joints = parts.clone().flat_map(|(part, own)| {
            let joints = own.joints.iter().enumerate();
            joints.map(move |(joint, own)| named(&own.name, joint_name(part, joint)))
        });
        let surfaces = self.surfaces.iter().enumerate();
        let materials = self.materials.iter().enumerate();
        let textures = self.textures.iter().enumerate();
        SceneNames {
            pieces: parts.map(|(part, _)| format!("part{part}")).collect(),
            joints: joints.collect(),
            surfaces: surfaces
                .map(|(position, surface)| named(&surface.name, surface_name(position)))
                .collect(),
            materials: materials
                .map(|(position, material)| named(&material.name, material_name(position)))
                .collect(),
            textures: textures
                .map(|(position, texture)| named(&texture.name, texture_name(position)))
                .collect(),
        }
    }
}

/// What a joint is called while the player has not named it.
pub(super) fn joint_name(part: usize, joint: usize) -> String {
    format!("part{part}_joint{joint}")
}

pub(super) fn surface_name(position: usize) -> String {
    format!("surface{position}")
}

pub(super) fn material_name(position: usize) -> String {
    format!("material{position}")
}

pub(super) fn texture_name(position: usize) -> String {
    format!("image{position}")
}

/// What the modelling programs call the movements, in their order.
///
/// A name that several movements have is followed by the place of each one, so that they are found again.
pub(super) fn movement_names(movements: &[Arc<DocumentMovement>]) -> Vec<String> {
    let place = |movement: &DocumentMovement| match movement.owner {
        MovementOwner::Body(key) => format!("movement{}_{}", key.group, key.index),
        MovementOwner::Part { part, index } => format!("part{part}_movement{index}"),
    };
    let mut uses: HashMap<&str, usize> = HashMap::new();
    for name in movements.iter().filter_map(|movement| movement.name.as_deref()) {
        *uses.entry(name).or_default() += 1;
    }
    let names = movements.iter().map(|movement| match movement.name.as_deref() {
        Some(name) if uses.get(name) == Some(&1) => name.to_owned(),
        Some(name) => format!("{name}_{}", place(movement)),
        None => place(movement),
    });
    names.collect()
}

#[cfg(test)]
mod tests {
    use capsule_model::animation::ClipKey;
    use capsule_model::scene::{BodyMotion, PieceAnimation};

    use super::*;

    #[test]
    fn movements_with_the_same_name_can_be_told_apart() {
        let movement = |index, name: Option<&str>| {
            Arc::new(DocumentMovement {
                name: name.map(str::to_owned),
                owner: MovementOwner::Body(ClipKey { group: 1, index }),
                animation: PieceAnimation::default(),
                motion: BodyMotion::default(),
                source: None,
                is_removed: false,
            })
        };
        let movements = [
            movement(0, Some("fall")),
            movement(1, Some("jump")),
            movement(2, None),
            movement(3, Some("fall")),
        ];
        let names = ["fall_movement1_0", "jump", "movement1_2", "fall_movement1_3"];
        assert_eq!(movement_names(&movements), names);
    }
}
