use std::collections::BTreeSet;
use std::sync::Arc;

use capsule_model::edit::MovementOwner;
use capsule_model::mesh::Mesh;
use capsule_model::scene::{BodyMotion, PieceAnimation, SceneFile, ScenePiece};
use capsule_model::skeleton::Skeleton;

use super::{
    DocumentJoint, DocumentMaterial, DocumentMovement, DocumentPart, DocumentSurface, DocumentTexture,
    NamedClip,
};

/// A model being edited, whose copies share everything that is the same.
#[derive(Debug, Clone, Default)]
pub struct ModelDocument {
    /// The model it starts from.
    pub base: Arc<SceneFile>,
    /// The movements of its body as their file has them.
    pub base_clips: Arc<[NamedClip]>,
    /// Its parts.
    pub parts: Vec<Arc<DocumentPart>>,
    /// Its surfaces.
    pub surfaces: Vec<Arc<DocumentSurface>>,
    /// Its materials.
    pub materials: Vec<Arc<DocumentMaterial>>,
    /// Its images.
    pub textures: Vec<Arc<DocumentTexture>>,
    /// The movements of its parts.
    pub movements: Vec<Arc<DocumentMovement>>,
}

impl ModelDocument {
    /// Opens a model, with the movements its body has in another file.
    #[must_use]
    pub fn open(scene: SceneFile, clips: Vec<NamedClip>) -> Self {
        let model = &scene.model;
        let parts: Vec<_> = scene.pieces.iter().map(part).collect();
        let surfaces = model.meshes.iter().map(|mesh| surface(mesh, &scene.pieces));
        let materials = model.materials.iter().map(|material| DocumentMaterial {
            name: None,
            material: material.clone(),
            source: None,
        });
        let textures = model.textures.iter().map(|image| DocumentTexture {
            name: None,
            image: image.clone(),
        });
        let bodies = clips.iter().map(|clip| body_movement(clip, &model.skeleton));
        let own = scene.pieces.iter().enumerate().flat_map(|(part, piece)| {
            let movements = piece.animations.iter().enumerate();
            movements.map(move |(index, animation)| DocumentMovement {
                name: None,
                owner: MovementOwner::Part { part, index },
                animation: animation.clone(),
                motion: BodyMotion::default(),
                source: None,
                is_removed: false,
            })
        });
        Self {
            parts: parts.into_iter().map(Arc::new).collect(),
            surfaces: surfaces.map(Arc::new).collect(),
            materials: materials.map(Arc::new).collect(),
            textures: textures.map(Arc::new).collect(),
            movements: bodies.chain(own).map(Arc::new).collect(),
            base_clips: clips.into(),
            base: Arc::new(scene),
        }
    }

    /// The surfaces of a part that are still there, with their positions.
    pub fn surfaces_of(&self, part: usize) -> impl Iterator<Item = (usize, &DocumentSurface)> {
        let surfaces = self.surfaces.iter().enumerate();
        surfaces
            .map(|(position, surface)| (position, surface.as_ref()))
            .filter(move |(_, surface)| surface.part == part && !surface.is_removed)
    }

    /// The images a material shows, with the position of the layer that shows each one.
    pub fn images_of(&self, material: usize) -> impl Iterator<Item = (usize, usize)> {
        let material = self.materials.get(material).into_iter();
        let layers = material.flat_map(|material| material.material.layers.iter().enumerate());
        let mut seen = BTreeSet::new();
        layers
            .filter(move |(_, layer)| seen.insert(layer.texture))
            .map(|(position, layer)| (position, layer.texture))
    }
}

/// A surface of a file, `pieces` being those of the file.
pub(super) fn surface(mesh: &Mesh, pieces: &[ScenePiece]) -> DocumentSurface {
    let first_joint = pieces.get(mesh.part).map_or(0, |piece| piece.first_joint);
    DocumentSurface {
        name: None,
        part: mesh.part,
        joint: mesh.joint.saturating_sub(first_joint),
        material: mesh.material,
        culling: mesh.culling,
        is_removed: false,
    }
}

/// A piece of a scene as a part.
pub(super) fn part(piece: &ScenePiece) -> DocumentPart {
    let joints = piece.skeleton.joints.iter().enumerate();
    DocumentPart {
        joints: joints
            .map(|(position, joint)| DocumentJoint {
                name: None,
                joint: joint.clone(),
                is_hidden: piece.hidden_joints.contains(&position),
                faces_camera: piece.facing_joints.contains(&position),
                is_removed: false,
            })
            .collect(),
        geometry: None,
    }
}

/// A movement of the body, given by the position of the joints instead of their slots.
pub(super) fn body_movement(clip: &NamedClip, skeleton: &Skeleton) -> DocumentMovement {
    let owner = MovementOwner::Body(clip.key);
    let tracks = clip.clip.tracks.iter();
    let joints = tracks.filter_map(|(slot, tracks)| Some((skeleton.joint_in(*slot)?, tracks.clone())));
    DocumentMovement {
        name: clip.name.clone(),
        owner,
        animation: PieceAnimation {
            length: clip.clip.length,
            joints: joints.collect(),
            ..PieceAnimation::default()
        },
        motion: DocumentMovement::unplayed(owner),
        source: None,
        is_removed: false,
    }
}

#[cfg(test)]
mod tests {
    use capsule_model::animation::{AnimationClip, ClipKey, JointTracks};
    use capsule_model::model::Model;
    use capsule_model::skeleton::Joint;
    use glam::{Affine3A, Vec3};

    use super::*;

    fn joint(parent: Option<usize>) -> Joint {
        Joint {
            parent,
            part: 0,
            translation: Vec3::X,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            inverse_bind: Affine3A::IDENTITY,
        }
    }

    #[test]
    fn a_document_has_the_parts_and_the_movements_of_its_scene() {
        let piece = |first_joint| ScenePiece {
            first_joint,
            skeleton: Arc::new(Skeleton {
                joints: vec![joint(None), joint(Some(0))],
                slots: vec![0, 1],
            }),
            hidden_joints: vec![1],
            animations: vec![PieceAnimation::default()],
            ..ScenePiece::default()
        };
        let scene = SceneFile {
            model: Model {
                skeleton: Arc::new(Skeleton {
                    joints: vec![joint(None); 4],
                    slots: vec![0, 7],
                }),
                ..Model::default()
            },
            pieces: vec![piece(0), piece(2)],
            camera: None,
        };
        let clip = NamedClip {
            key: ClipKey { group: 3, index: 1 },
            name: Some("run".to_owned()),
            clip: AnimationClip {
                length: 12.0,
                tracks: [(7, JointTracks::default()), (9, JointTracks::default())].into(),
            },
        };
        let document = ModelDocument::open(scene, vec![clip]);
        assert_eq!(document.parts.len(), 2);
        assert_eq!(
            document.parts[1].piece(2),
            ScenePiece {
                animations: Vec::new(),
                ..piece(2)
            }
        );
        let [run, body, other] = &document.movements[..] else {
            panic!("{:?}", document.movements);
        };
        assert_eq!(run.animation.joints.keys().copied().collect::<Vec<_>>(), [1]);
        assert_eq!((run.animation.length, run.owner.part()), (12.0, 0));
        assert_eq!(body.owner, MovementOwner::Part { part: 0, index: 0 });
        assert_eq!(other.owner.part(), 1);
    }
}
