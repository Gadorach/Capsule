use super::{ExchangeJoints, ExchangeScene};
use crate::interchange::SceneNames;

impl ExchangeScene {
    /// What the file calls what the scene is made of, then the names of the movements of each piece.
    ///
    /// What the file gives no name to has an empty one.
    pub(crate) fn names(&self) -> (SceneNames, Vec<Vec<Vec<String>>>) {
        let joints = ExchangeJoints::new(&self.nodes);
        let nodes = self.nodes.iter().enumerate();
        let nodes = nodes.filter(|(node, _)| joints.place(*node).is_some());
        let own_joints: Vec<_> = nodes
            .map(|(_, node)| node.name.clone().unwrap_or_default())
            .collect();
        let surfaces = self.surfaces.iter().filter(|surface| surface.is_held(&joints));
        let clips: Vec<_> = self
            .movements
            .iter()
            .map(|movement| movement.clip(&joints))
            .collect();
        let movements = (0..joints.part_count).map(|part| {
            let own = clips.iter().zip(&self.movements);
            let own = own.filter(|(clip, _)| clip.tracks.range(joints.of_part(part)).next().is_some());
            own.map(|(_, movement)| movement.names.clone()).collect()
        });
        let movements = movements.collect();
        let pieces = (0..joints.part_count).map(|part| own_joints[joints.of_part(part).start].clone());
        let names = SceneNames {
            pieces: pieces.collect(),
            surfaces: surfaces
                .map(|surface| surface.name.clone().unwrap_or_default())
                .collect(),
            materials: self
                .materials
                .iter()
                .map(|material| material.name.clone().unwrap_or_default())
                .collect(),
            textures: self.pictures.iter().map(|picture| picture.name.clone()).collect(),
            joints: own_joints,
        };
        (names, movements)
    }
}

#[cfg(test)]
mod tests {
    use glam::{Affine3A, Quat, Vec3};

    use super::*;
    use crate::exchange::{ExchangeNode, ExchangeSurface, SurfaceBinding};

    #[test]
    fn only_what_the_scene_has_is_named() {
        let node = |name: &str, parent, is_holder| ExchangeNode {
            name: Some(name.to_owned()),
            parent,
            translation: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
            is_holder,
        };
        let surface = |name: Option<&str>, node| ExchangeSurface {
            name: name.map(str::to_owned),
            material: None,
            corners: Vec::new(),
            indices: Vec::new(),
            bindings: vec![SurfaceBinding {
                node,
                placement: Affine3A::IDENTITY,
            }],
            is_coloured: false,
        };
        let scene = ExchangeScene {
            nodes: vec![
                node("body", None, false),
                node("lamp", Some(0), true),
                node("arm", Some(0), false),
            ],
            surfaces: vec![
                surface(Some("skin"), 0),
                surface(Some("light"), 1),
                surface(None, 2),
            ],
            ..ExchangeScene::default()
        };
        let (names, movements) = scene.names();
        assert_eq!(names.joints, ["body", "arm"]);
        assert_eq!(names.pieces, ["body"]);
        assert_eq!(names.surfaces, ["skin", ""]);
        assert!(movements.iter().all(Vec::is_empty));
    }
}
