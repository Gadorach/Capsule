use std::collections::BTreeMap;

use super::skeleton::lay_joints;
use super::{
    AddedSurface, Fingerprint, LookEdit, ModelEditError, ModelGeometry, MovementEdit, MovementOwner,
    PartEdit, SurfaceEdit, SurfaceLookEdit, SurfaceSource,
};
use crate::animation::AnimationSet;
use crate::material::TexturePlacement;
use crate::mesh::Mesh;
use crate::scene::{PieceAnimation, SceneFile, ScenePiece};

/// What has been changed in a model, or in the movements of a body, which are in a file of their own.
///
/// What it says of a surface goes with the fingerprint of this one, so that it never changes another model.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModelEdit {
    /// The surfaces of the model that it changes or takes vertices from, as they were when it was made.
    pub made_on: BTreeMap<usize, Fingerprint>,
    /// The surfaces of the model that are not held or seen as before, by their positions.
    pub surfaces: BTreeMap<usize, SurfaceLookEdit>,
    /// The surfaces that are added after those of the model.
    pub added: Vec<AddedSurface>,
    /// What has been changed in the triangles.
    pub geometry: ModelGeometry,
    /// What has been changed in the joints, by their part.
    pub joints: BTreeMap<usize, PartEdit>,
    /// What has been changed in the materials and in the images.
    pub look: LookEdit,
    /// What has been changed in the movements, and those that are added.
    pub movements: BTreeMap<MovementOwner, MovementEdit>,
}

impl ModelEdit {
    /// Whether it changes nothing.
    #[must_use]
    pub fn is_none(&self) -> bool {
        self.surfaces.is_empty()
            && self.added.is_empty()
            && self.geometry.is_none()
            && self.joints.is_empty()
            && self.look.is_none()
            && self.movements.is_empty()
    }

    /// Whether everything it changes is in a model.
    ///
    /// # Errors
    /// Fails when it was made on another model.
    pub fn check(&self, scene: &SceneFile) -> Result<(), ModelEditError> {
        let changed = self.surfaces.keys().chain(self.geometry.surfaces.keys());
        for surface in changed.chain(self.made_on.keys()) {
            let mesh = scene.model.meshes.get(*surface);
            let mesh = mesh.ok_or(ModelEditError::MissingSurface { surface: *surface })?;
            if self.made_on.get(surface) != Some(&Fingerprint::of(mesh)) {
                return Err(ModelEditError::OtherSurface { surface: *surface });
            }
        }
        for (surface, look) in &self.surfaces {
            let part = scene.model.meshes.get(*surface).map_or(0, |mesh| mesh.part);
            self.check_place(scene, part, look.joint, look.material)?;
        }
        for added in &self.added {
            self.check_place(scene, added.part, Some(added.joint), Some(added.material))?;
        }
        let (count, found) = (self.added.len(), self.geometry.added.len());
        if count != found {
            return Err(ModelEditError::MissingTriangles { count, found });
        }
        self.look.check(&scene.model)?;
        self.pieces(scene)?;
        self.animations(scene).map(|_| ())
    }

    /// Changes a model.
    ///
    /// Its surfaces keep their positions, those that are taken away having no triangle any more.
    ///
    /// # Errors
    /// Fails when it was made on another model, which is then left as it was.
    pub fn apply(&self, scene: &mut SceneFile) -> Result<(), ModelEditError> {
        self.check(scene)?;
        let first_joints: Vec<_> = scene.pieces.iter().map(|piece| piece.first_joint).collect();
        let first_joint = |part: usize| first_joints.get(part).copied().unwrap_or_default();
        let meshes = &scene.model.meshes;
        let change = |surface: usize, mesh: &Mesh, part: usize, edit: &SurfaceEdit| {
            let source = SurfaceSource {
                mesh,
                meshes,
                first_joint: first_joint(part),
            };
            let changed = edit.apply(&source);
            changed.map_err(|source| ModelEditError::Surface { surface, source })
        };
        let changed = self.geometry.surfaces.iter().map(|(surface, edit)| {
            let mesh = meshes.get(*surface);
            let mesh = mesh.ok_or(ModelEditError::MissingSurface { surface: *surface })?;
            Ok((*surface, change(*surface, mesh, mesh.part, edit)?))
        });
        let changed = changed.collect::<Result<Vec<_>, _>>()?;
        let added = self.added.iter().zip(&self.geometry.added).enumerate();
        let added = added.map(|(position, (surface, edit))| {
            let mesh = change(meshes.len() + position, &Mesh::default(), surface.part, edit)?;
            Ok(Mesh {
                part: surface.part,
                joint: first_joint(surface.part) + surface.joint,
                material: surface.material,
                culling: surface.culling,
                ..mesh
            })
        });
        let added = added.collect::<Result<Vec<_>, _>>()?;
        let mut pieces = self.pieces(scene)?;
        for (part, animations) in self.animations(scene)? {
            if let Some(piece) = pieces.get_mut(part) {
                piece.animations = animations;
            }
        }
        self.place_layers(scene, &mut pieces);
        let meshes = &mut scene.model.meshes;
        for (surface, mesh) in changed {
            meshes[surface] = mesh;
        }
        for (surface, look) in &self.surfaces {
            let mesh = &mut meshes[*surface];
            mesh.joint = look
                .joint
                .map_or(mesh.joint, |joint| first_joint(mesh.part) + joint);
            mesh.material = look.material.unwrap_or(mesh.material);
            mesh.culling = look.culling.unwrap_or(mesh.culling);
            if look.is_removed {
                *mesh = Mesh {
                    part: mesh.part,
                    joint: mesh.joint,
                    material: mesh.material,
                    culling: mesh.culling,
                    ..Mesh::default()
                };
            }
        }
        meshes.extend(added);
        self.look.apply(&mut scene.model);
        if self.joints.is_empty() {
            scene.pieces = pieces;
        } else {
            lay_joints(scene, pieces);
        }
        Ok(())
    }

    /// Changes the movements of a body.
    ///
    /// # Errors
    /// Fails when it was made on other movements, which are then left as they were.
    pub fn apply_to_clips(&self, set: &mut AnimationSet) -> Result<(), ModelEditError> {
        let changed = self.movements.iter().map(|(movement, edit)| {
            let find = |movement: &MovementOwner| match movement {
                MovementOwner::Body(key) => Some((*key, set.clips.get(key))),
                MovementOwner::Part { .. } => None,
            };
            let missing = ModelEditError::MissingMovement { movement: *movement };
            let (key, own) = find(movement).ok_or(missing)?;
            let source = edit.source.as_ref().and_then(find).and_then(|(_, source)| source);
            Ok((key, edit.clip(*movement, own.or(source))?))
        });
        for (key, clip) in changed.collect::<Result<Vec<_>, ModelEditError>>()? {
            match clip {
                Some(clip) => _ = set.clips.insert(key, clip),
                None => _ = set.clips.remove(&key),
            }
        }
        Ok(())
    }

    /// The pieces of a model once their joints are changed.
    fn pieces(&self, scene: &SceneFile) -> Result<Vec<ScenePiece>, ModelEditError> {
        let mut pieces = scene.pieces.clone();
        for (part, edit) in &self.joints {
            let piece = pieces.get_mut(*part);
            let piece = piece.ok_or(ModelEditError::MissingPart { part: *part })?;
            *piece = edit.apply(*part, piece)?;
        }
        Ok(pieces)
    }

    /// The movements of the parts that have changed.
    fn animations(&self, scene: &SceneFile) -> Result<BTreeMap<usize, Vec<PieceAnimation>>, ModelEditError> {
        let mut changed: BTreeMap<usize, Vec<PieceAnimation>> = BTreeMap::new();
        for (movement, edit) in &self.movements {
            let missing = ModelEditError::MissingMovement { movement: *movement };
            let MovementOwner::Part { part, index } = *movement else {
                return Err(missing);
            };
            let piece = scene
                .pieces
                .get(part)
                .ok_or(ModelEditError::MissingPart { part })?;
            if index >= piece.animations.len() + self.movements.len() {
                return Err(missing);
            }
            let source = edit.source.and_then(|source| match source {
                MovementOwner::Part { part, index } => scene.pieces.get(part)?.animations.get(index),
                MovementOwner::Body(_) => None,
            });
            let count = scene.model.materials.len() + self.look.added_materials.len();
            let mut materials = edit.material_tracks.keys().map(|place| place.material);
            if let Some(material) = materials.find(|material| *material >= count) {
                return Err(ModelEditError::MissingMaterial { material });
            }
            let old = piece.animations.get(index).or(source);
            let animation = edit.animation(*movement, old, |material, layer| {
                let placement = self.placement(scene, material, layer);
                placement.unwrap_or_default()
            })?;
            let animations = changed.entry(part).or_insert_with(|| piece.animations.clone());
            if index >= animations.len() {
                animations.resize_with(index + 1, PieceAnimation::default);
            }
            animations[index] = animation;
        }
        Ok(changed)
    }

    /// Makes the movements of the pieces start from the textures as they are placed once the materials are changed.
    fn place_layers(&self, scene: &SceneFile, pieces: &mut [ScenePiece]) {
        for material in self.look.changed_materials(scene.model.materials.len()) {
            for movement in pieces.iter_mut().flat_map(|piece| &mut piece.animations) {
                movement.place_layers(material, |layer| self.placement(scene, material, layer));
            }
        }
    }

    /// How a texture of a material is placed when it does not move, once the materials are changed.
    fn placement(&self, scene: &SceneFile, material: usize, layer: usize) -> Option<TexturePlacement> {
        let own = self.look.material(&scene.model, material)?;
        let origin = self.look.origin(scene.model.materials.len(), material);
        Some(scene.placement_at_rest(origin, layer, own.layers.get(layer)?))
    }

    /// Whether a model has a part, a joint of this part, and a material, or is given them.
    fn check_place(
        &self,
        scene: &SceneFile,
        part: usize,
        joint: Option<usize>,
        material: Option<usize>,
    ) -> Result<(), ModelEditError> {
        let piece = scene.pieces.get(part);
        let piece = piece.ok_or(ModelEditError::MissingPart { part })?;
        let added = self.joints.get(&part).map_or(0, |edit| edit.added.len());
        if let Some(joint) = joint.filter(|joint| *joint >= piece.skeleton.joints.len() + added) {
            return Err(ModelEditError::MissingJoint { part, joint });
        }
        let count = scene.model.materials.len() + self.look.added_materials.len();
        match material.filter(|material| *material >= count) {
            Some(material) => Err(ModelEditError::MissingMaterial { material }),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::{Affine3A, Vec2, Vec3, Vec4};

    use super::*;
    use crate::animation::{AnimationClip, ClipKey};
    use crate::edit::{
        AddedJoint, AddedMaterial, AddedVertex, JointEdit, LayerEdit, MaterialEdit, SourceVertex, VertexShift,
    };
    use crate::material::{Material, TextureLayer};
    use crate::mesh::{FaceCulling, Vertex};
    use crate::model::Model;
    use crate::skeleton::{Joint, Skeleton};
    use crate::texture::TextureImage;

    /// Two parts of one joint, each with a triangle.
    fn scene() -> SceneFile {
        let joint = Joint {
            parent: None,
            part: 0,
            translation: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            inverse_bind: Affine3A::IDENTITY,
        };
        let piece = |first_joint| ScenePiece {
            first_joint,
            skeleton: Arc::new(Skeleton {
                joints: vec![joint.clone()],
                slots: vec![0],
            }),
            ..ScenePiece::default()
        };
        let mesh = |part: u16| Mesh {
            part: part.into(),
            joint: part.into(),
            vertices: [Vec3::ZERO, Vec3::X, Vec3::Y]
                .map(|place| Vertex {
                    position: place + Vec3::Z * f32::from(part),
                    normal: Vec3::Z,
                    coordinates: Vec2::ZERO,
                    colour: Vec4::ONE,
                    joints: [part; _],
                    weights: [1.0, 0.0, 0.0, 0.0],
                })
                .into(),
            indices: vec![0, 1, 2],
            ..Mesh::default()
        };
        SceneFile {
            model: Model {
                skeleton: Arc::new(Skeleton {
                    joints: vec![
                        joint.clone(),
                        Joint {
                            part: 1,
                            ..joint.clone()
                        },
                    ],
                    slots: vec![0],
                }),
                meshes: vec![mesh(0), mesh(1)],
                materials: vec![Material::default()],
                ..Model::default()
            },
            pieces: vec![piece(0), piece(1)],
            camera: None,
        }
    }

    fn made_on(surfaces: &[usize]) -> BTreeMap<usize, Fingerprint> {
        let scene = scene();
        let surfaces = surfaces.iter();
        surfaces
            .map(|surface| (*surface, Fingerprint::of(&scene.model.meshes[*surface])))
            .collect()
    }

    /// An edit that raises a vertex of the second surface.
    fn raised() -> ModelEdit {
        let shift = VertexShift {
            position: Vec3::Y,
            ..VertexShift::default()
        };
        let edit = SurfaceEdit {
            moved: [(1, shift)].into(),
            ..SurfaceEdit::default()
        };
        ModelEdit {
            made_on: made_on(&[1]),
            geometry: ModelGeometry {
                surfaces: [(1, edit)].into(),
                added: Vec::new(),
            },
            ..ModelEdit::default()
        }
    }

    #[test]
    fn a_surface_is_changed_added_and_taken_away() {
        let mut changed = scene();
        raised().apply(&mut changed).expect("the same model");
        assert_eq!(changed.model.meshes[0], scene().model.meshes[0]);
        assert_eq!(changed.model.meshes[1].vertices[1].position, Vec3::ONE);
        let corner = |vertex| AddedVertex {
            sources: vec![(SourceVertex { surface: 0, vertex }, 1.0)],
            ..AddedVertex::default()
        };
        let edit = ModelEdit {
            made_on: made_on(&[0, 1]),
            surfaces: [(
                1,
                SurfaceLookEdit {
                    is_removed: true,
                    ..SurfaceLookEdit::default()
                },
            )]
            .into(),
            added: vec![AddedSurface {
                name: None,
                part: 1,
                joint: 0,
                material: 0,
                culling: FaceCulling::None,
            }],
            geometry: ModelGeometry {
                surfaces: BTreeMap::new(),
                added: vec![SurfaceEdit {
                    added: [0, 1, 2].map(corner).into(),
                    faces: vec![vec![0, 1, 2]],
                    ..SurfaceEdit::default()
                }],
            },
            ..ModelEdit::default()
        };
        let mut changed = scene();
        edit.apply(&mut changed).expect("the same model");
        let [_, removed, added] = &changed.model.meshes[..] else {
            panic!("{:?}", changed.model.meshes);
        };
        assert!(removed.vertices.is_empty() && removed.indices.is_empty());
        assert_eq!((added.part, added.joint, added.vertices.len()), (1, 1, 3));
    }

    #[test]
    fn a_joint_that_is_added_carries_a_surface_and_moves_those_of_the_next_part() {
        let body = scene().pieces[0].skeleton.joints.clone();
        let edit = ModelEdit {
            made_on: made_on(&[0]),
            surfaces: [(
                0,
                SurfaceLookEdit {
                    joint: Some(1),
                    material: Some(1),
                    ..SurfaceLookEdit::default()
                },
            )]
            .into(),
            joints: [(
                0,
                PartEdit {
                    made_on: Some(Fingerprint::of_joints(&body)),
                    joints: [(
                        0,
                        JointEdit {
                            moved: Vec3::Y,
                            ..JointEdit::default()
                        },
                    )]
                    .into(),
                    added: vec![AddedJoint::default()],
                },
            )]
            .into(),
            look: LookEdit {
                added_materials: vec![AddedMaterial::default()],
                ..LookEdit::default()
            },
            ..ModelEdit::default()
        };
        let mut changed = scene();
        edit.apply(&mut changed).expect("the same model");
        let [first, second] = &changed.model.meshes[..] else {
            panic!("{:?}", changed.model.meshes);
        };
        assert_eq!((first.joint, first.material, second.joint), (1, 1, 2));
        assert_eq!(second.vertices[0].joints, [2; _]);
        assert_eq!(changed.pieces[1].first_joint, 2);
        let joints = &changed.model.skeleton.joints;
        let places = joints
            .iter()
            .map(|joint| (joint.part, joint.parent, joint.translation));
        assert_eq!(
            places.collect::<Vec<_>>(),
            [
                (0, None, Vec3::Y),
                (0, Some(0), Vec3::ZERO),
                (1, None, Vec3::ZERO)
            ]
        );
        assert_eq!(changed.model.skeleton.slots, [0, 256]);
    }

    #[test]
    fn a_movement_is_added_to_a_part_and_to_a_body() {
        let added = PieceAnimation {
            length: 8.0,
            ..PieceAnimation::default()
        };
        let edit = |movement| ModelEdit {
            movements: [(
                movement,
                MovementEdit::between(&PieceAnimation::default(), &added),
            )]
            .into(),
            ..ModelEdit::default()
        };
        let own = MovementOwner::Part { part: 1, index: 0 };
        let mut changed = scene();
        edit(own).apply(&mut changed).expect("the same model");
        assert_eq!(changed.pieces[1].animations, std::slice::from_ref(&added));
        let far = MovementOwner::Part { part: 1, index: 9 };
        let refused = edit(far).apply(&mut scene());
        assert_eq!(refused, Err(ModelEditError::MissingMovement { movement: far }));
        let key = ClipKey { group: 2, index: 3 };
        let mut set = AnimationSet::default();
        edit(MovementOwner::Body(key))
            .apply_to_clips(&mut set)
            .expect("a body");
        let clip = AnimationClip {
            length: 8.0,
            ..AnimationClip::default()
        };
        assert_eq!(set.clips, [(key, clip)].into());
        let refused = edit(own).apply_to_clips(&mut set);
        assert_eq!(refused, Err(ModelEditError::MissingMovement { movement: own }));
    }

    #[test]
    fn a_movement_starts_from_the_textures_as_they_are_placed() {
        let rest = TexturePlacement {
            repeat: Vec2::splat(2.0),
            ..TexturePlacement::default()
        };
        let moved = TexturePlacement {
            translation: Vec2::X,
            ..rest
        };
        let mut file = scene();
        let layer = TextureLayer {
            placement: rest.affine(),
            ..TextureLayer::showing(0)
        };
        file.model.textures = vec![TextureImage::new(1, 1, vec![0; 4])];
        file.model.materials[0].layers = vec![layer.clone(), layer.clone()];
        let mut movement = PieceAnimation::default();
        for layer in [0, 1] {
            movement.material_mut(0).layer_mut(layer, rest);
        }
        file.pieces[1].animations = vec![movement];
        // The first texture leaves, so that the second one, which is moved, takes its place.
        let edit = ModelEdit {
            look: LookEdit {
                materials: [(
                    0,
                    MaterialEdit {
                        removed_layers: [0].into(),
                        layers: [(
                            1,
                            LayerEdit {
                                placement: Some(moved.affine()),
                                ..LayerEdit::default()
                            },
                        )]
                        .into(),
                        ..MaterialEdit::default()
                    },
                )]
                .into(),
                ..LookEdit::default()
            },
            ..ModelEdit::default()
        };
        edit.apply(&mut file).expect("the same model");
        let rests = |scene: &SceneFile| {
            let materials = &scene.pieces[1].animations[0].materials;
            materials[0]
                .layers
                .iter()
                .map(|layer| layer.rest)
                .collect::<Vec<_>>()
        };
        assert_eq!(rests(&file), [moved, rest]);
    }

    #[test]
    fn a_change_follows_another_one_that_touches_something_else() {
        let mut changed = scene();
        let look = ModelEdit {
            made_on: made_on(&[0]),
            surfaces: [(
                0,
                SurfaceLookEdit {
                    culling: Some(FaceCulling::Front),
                    ..SurfaceLookEdit::default()
                },
            )]
            .into(),
            ..ModelEdit::default()
        };
        raised().apply(&mut changed).expect("the same model");
        look.apply(&mut changed).expect("the surface is as it was");
        assert_eq!(changed.model.meshes[0].culling, FaceCulling::Front);
        let refused = raised().apply(&mut changed);
        assert_eq!(refused, Err(ModelEditError::OtherSurface { surface: 1 }));
    }

    #[test]
    fn another_model_is_refused_and_left_as_it_was() {
        let mut other = scene();
        other.model.meshes[1].vertices[0].position.x = 7.0;
        let before = other.clone();
        let refused = raised().apply(&mut other);
        assert_eq!(refused, Err(ModelEditError::OtherSurface { surface: 1 }));
        assert_eq!(other, before);
        other.model.meshes.pop();
        let refused = raised().apply(&mut other);
        assert_eq!(refused, Err(ModelEditError::MissingSurface { surface: 1 }));
        let added = |part, joint, material| ModelEdit {
            added: vec![AddedSurface {
                name: None,
                part,
                joint,
                material,
                culling: FaceCulling::Back,
            }],
            ..ModelEdit::default()
        };
        let refused = |edit: ModelEdit| edit.apply(&mut scene()).expect_err("another model");
        assert_eq!(refused(added(2, 0, 0)), ModelEditError::MissingPart { part: 2 });
        assert_eq!(
            refused(added(1, 3, 0)),
            ModelEditError::MissingJoint { part: 1, joint: 3 }
        );
        assert_eq!(
            refused(added(1, 0, 5)),
            ModelEditError::MissingMaterial { material: 5 }
        );
        assert_eq!(
            refused(added(1, 0, 0)),
            ModelEditError::MissingTriangles { count: 1, found: 0 }
        );
    }
}
