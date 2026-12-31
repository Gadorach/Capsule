use std::sync::Arc;

use capsule_model::scene::{BodyMotion, PieceAnimation, PieceMoment, PiecePose, SceneFile, ScenePiece};
use capsule_model::skeleton::Joint;
use capsule_simulation::battle::{BattleError, ShownBorg};
use glam::{Affine3A, Vec3};

use super::{ActorTrail, ModelSource, OwnFitting, Shared, Widening};

/// A piece of a scene, placed on a screen.
#[derive(Debug, Clone)]
pub struct Actor {
    /// Where the surfaces of the piece come from.
    pub source: ModelSource,
    /// Scene of the piece.
    pub scene: Arc<SceneFile>,
    /// Position of the piece in the scene.
    pub piece: usize,
    /// Whether the piece is drawn.
    pub is_visible: bool,
    /// Whether the joints that are hidden until something shows them are drawn too.
    pub shows_hidden: bool,
    /// Place given to the piece, instead of its own.
    pub translation: Option<Vec3>,
    /// Angles in degrees given to the piece, instead of its own.
    pub rotation: Option<Vec3>,
    /// Size given to the piece, instead of its own.
    pub scale: Option<Vec3>,
    /// What the size of the piece is multiplied by, even when its movement changes it.
    pub zoom: f32,
    /// Turn in degrees around its own axes, after all the others.
    pub spin: Vec3,
    /// Whether the Y axis of the piece always goes to the camera, its X axis staying along the one of the scene.
    pub faces_camera: bool,
    /// Whether the piece leans around the X axis of the scene until its Z axis goes to the camera.
    pub leans_to_camera: bool,
    /// Whether the piece is turned as the camera is, as if it were drawn on the screen.
    pub is_flat: bool,
    /// Whether the piece is drawn over what its layer has drawn before it, even where that is nearer.
    pub is_over_all: bool,
    /// Whether what is seen through the piece is only what its layer has drawn before it, as for opaque pieces.
    pub is_early: bool,
    /// Positions of the joints of the piece that show nothing, whatever its movement does.
    pub left_out: Vec<usize>,
    /// The borg its joints are those of, if it is a borg that acts as in a battle.
    pub borg: Option<Shared<ShownBorg>>,
    /// Position of the movement it plays, if any.
    pub animation: Option<usize>,
    /// Moment of the movement, in frames.
    pub frame: f32,
    /// Moment of the change of shape, in frames, instead of the moment of the movement.
    pub shape: Option<f32>,
    /// Moment of the change of the materials, in frames, instead of the moment of the movement.
    pub look: Option<f32>,
    /// Frames the movement goes on by at each tick.
    pub speed: f32,
    /// Whether the movement starts again at its end.
    pub repeats: bool,
    /// Colour given to the materials of the piece, instead of their own.
    pub paint: Option<Vec3>,
    /// Colour the materials of the piece take in the shade, instead of their own.
    pub shade: Option<Vec3>,
    /// Single colour that hides the look of the piece, whatever its materials and its lights.
    pub cover: Option<Vec3>,
    /// What the colours of the piece are multiplied by.
    pub colour: Vec3,
    /// What the opacity of the piece is multiplied by.
    pub opacity: f32,
    /// Where it goes on a picture of another shape, unless it is as the rest of the layer.
    pub fitting: OwnFitting,
    /// The room it takes beyond its own, if any.
    pub widening: Option<Widening>,
    /// The trail its piece shows, when this is the ribbon of one.
    pub trail: Option<ActorTrail>,
}

impl Actor {
    /// A piece at rest.
    #[must_use]
    pub const fn new(source: ModelSource, scene: Arc<SceneFile>, piece: usize) -> Self {
        Self {
            source,
            scene,
            piece,
            is_visible: true,
            shows_hidden: false,
            translation: None,
            rotation: None,
            scale: None,
            zoom: 1.0,
            spin: Vec3::ZERO,
            faces_camera: false,
            leans_to_camera: false,
            is_flat: false,
            is_over_all: false,
            is_early: false,
            left_out: Vec::new(),
            borg: None,
            animation: None,
            frame: 0.0,
            shape: None,
            look: None,
            speed: 0.0,
            repeats: false,
            paint: None,
            shade: None,
            cover: None,
            colour: Vec3::ONE,
            opacity: 1.0,
            fitting: OwnFitting::AS_ITS_LAYER,
            widening: None,
            trail: None,
        }
    }

    /// The piece in its scene.
    #[must_use]
    pub fn piece(&self) -> Option<&ScenePiece> {
        self.scene.pieces.get(self.piece)
    }

    /// Reads something of the borg it is, if it is a borg that acts as in a battle.
    pub fn of_borg<Read>(&self, read: impl FnOnce(&ShownBorg) -> Read) -> Option<Read> {
        self.borg.as_ref().map(|borg| read(&borg.lock()))
    }

    /// The movement it plays.
    #[must_use]
    pub fn movement(&self) -> Option<&PieceAnimation> {
        self.piece()?.animations.get(self.animation?)
    }

    /// Length of its movement in frames, nothing lasting no time.
    #[must_use]
    pub fn length(&self) -> f32 {
        self.movement().map_or(0.0, |movement| movement.length)
    }

    /// Whether its movement has reached its last frame.
    #[must_use]
    pub fn is_over(&self) -> bool {
        self.frame >= self.length()
    }

    /// Place of the piece in its scene, before anything moves it.
    #[must_use]
    pub fn rest_translation(&self) -> Vec3 {
        self.first_joint(|joint| joint.translation)
    }

    /// Angles of the piece in degrees, before anything turns it.
    #[must_use]
    pub fn rest_rotation(&self) -> Vec3 {
        self.first_joint(|joint| joint.rotation.map(f32::to_degrees))
    }

    /// Size of the piece, before anything changes it.
    #[must_use]
    pub fn rest_scale(&self) -> Vec3 {
        let root = self.piece().and_then(|piece| piece.skeleton.joints.first());
        root.map_or(Vec3::ONE, |joint| joint.scale)
    }

    /// The joints of the piece now.
    #[must_use]
    pub fn pose(&self) -> PiecePose {
        let mut pose = self.piece_pose();
        if let Some(borg) = &self.borg {
            let borg = borg.lock();
            borg.placed(self.model_place(&pose))
                .joints()
                .clone_into(&mut pose.joints);
            let held = &borg.pose().held_parts;
            let joints = self.piece().into_iter().flat_map(|piece| &piece.skeleton.joints);
            for (joint, is_visible) in joints.zip(&mut pose.visible) {
                *is_visible |= held.contains(&joint.part);
            }
        }
        if self.shows_hidden {
            pose.visible.fill(true);
        }
        for joint in &self.left_out {
            if let Some(is_visible) = pose.visible.get_mut(*joint) {
                *is_visible = false;
            }
        }
        pose
    }

    /// What puts the whole model where the piece is now.
    #[must_use]
    pub fn place_of_model(&self) -> Affine3A {
        self.model_place(&self.piece_pose())
    }

    /// The same, the joints of the piece being given.
    fn model_place(&self, pose: &PiecePose) -> Affine3A {
        let rest = self.piece().and_then(|piece| piece.skeleton.joints.first());
        let rest = rest.map_or(Affine3A::IDENTITY, |root| {
            Joint::transform(root.translation, root.rotation, root.scale)
        });
        let root = pose.joints.first().copied().unwrap_or(Affine3A::IDENTITY);
        root * rest.inverse()
    }

    /// The joints of the piece as its scene moves them.
    fn piece_pose(&self) -> PiecePose {
        let moment = PieceMoment {
            animation: self.movement().map(|movement| (movement, self.frame)),
            motion: BodyMotion::default(),
            translation: self.translation,
            rotation: self.rotation.map(|angles| angles.map(f32::to_radians)),
            scale: self.scale,
            zoom: Some(self.zoom),
            spin: self.spin.map(f32::to_radians),
        };
        self.piece()
            .map_or_else(PiecePose::default, |piece| piece.pose(&moment))
    }

    /// Place of the piece now, given by its first joint.
    #[must_use]
    pub fn place(&self) -> Vec3 {
        self.pose()
            .joints
            .first()
            .map_or(Vec3::ZERO, |joint| joint.translation.into())
    }

    /// Whether the first joint of the piece is shown now.
    #[must_use]
    pub fn is_shown(&self) -> bool {
        self.pose().visible.first().copied().unwrap_or_default()
    }

    /// The joint at the end of a branch that leaves the first joint, going each time to the first child.
    #[must_use]
    pub fn branch_end(&self, branch: usize) -> Option<usize> {
        let joints = &self.piece()?.skeleton.joints;
        let children = |parent: usize| {
            let joints = joints.iter().enumerate();
            joints
                .filter(move |(_, joint)| joint.parent == Some(parent))
                .map(|(position, _)| position)
        };
        let mut end = children(0).nth(branch)?;
        while let Some(child) = children(end).next() {
            end = child;
        }
        Some(end)
    }

    /// The joint in a slot of the skeleton that every borg shares, if the piece has one there.
    #[must_use]
    pub fn joint_in_slot(&self, slot: usize) -> Option<usize> {
        self.piece()?.skeleton.joint_in(slot)
    }

    /// Puts the piece where a joint of another one is now, with its turn and its size.
    /// `held` is the place of the piece relative to the joint.
    pub fn follow(&mut self, other: &Self, joint: usize, held: Affine3A) {
        let Some(joint) = other.pose().joints.get(joint).copied() else {
            return;
        };
        let (scale, rotation, translation) = (joint * held).to_scale_rotation_translation();
        self.translation = Some(translation);
        self.rotation = Some(Joint::angles(rotation).map(f32::to_degrees));
        self.scale = Some(scale);
    }

    /// Makes the movement go on by one tick, or the borg act where the last tick has left it.
    ///
    /// # Errors
    /// Fails when a script of the borg fails.
    pub(crate) fn advance(&mut self) -> Result<(), BattleError> {
        if let Some(borg) = &self.borg {
            borg.lock().advance(self.place_of_model())?;
        }
        let length = self.length();
        self.frame += self.speed;
        if self.frame <= length && self.frame >= 0.0 {
            return Ok(());
        }
        self.frame = if self.repeats && length > 0.0 {
            self.frame.rem_euclid(length)
        } else {
            self.frame.clamp(0.0, length)
        };
        Ok(())
    }

    /// Stretches the ribbon of its trail, once what leaves it is where the tick puts it.
    pub(crate) fn stretch(&mut self) {
        let mesh = self.scene.model.meshes.first();
        let start = self.trail.as_mut().zip(mesh);
        if let Some(start) = start.and_then(|(trail, mesh)| trail.follow(mesh)) {
            self.translation = Some(start);
        }
    }

    fn first_joint(&self, read: impl Fn(&Joint) -> Vec3) -> Vec3 {
        let root = self.piece().and_then(|piece| piece.skeleton.joints.first());
        root.map_or(Vec3::ZERO, read)
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::asset::AssetReference;
    use capsule_model::skeleton::Skeleton;

    use super::*;

    fn moving_actor(repeats: bool) -> Actor {
        let scene = SceneFile {
            pieces: vec![ScenePiece {
                animations: vec![PieceAnimation {
                    length: 10.0,
                    ..PieceAnimation::default()
                }],
                ..ScenePiece::default()
            }],
            ..SceneFile::default()
        };
        let asset = AssetReference::whole("scene.arc".to_owned().try_into().expect("a valid name"));
        Actor {
            animation: Some(0),
            frame: 8.0,
            speed: 1.5,
            repeats,
            ..Actor::new(asset.into(), Arc::new(scene), 0)
        }
    }

    #[test]
    fn a_movement_stops_at_its_end() {
        let mut actor = moving_actor(false);
        actor.advance().expect("nothing fails");
        assert!(!actor.is_over());
        actor.advance().expect("nothing fails");
        assert_eq!(actor.frame, 10.0);
        assert!(actor.is_over());
    }

    /// An actor that does not move, whose joints have these parents.
    fn still_actor(parents: &[Option<usize>]) -> Actor {
        let joint = |&parent| Joint {
            parent,
            part: 0,
            translation: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            inverse_bind: Affine3A::IDENTITY,
        };
        let piece = ScenePiece {
            skeleton: Arc::new(Skeleton {
                joints: parents.iter().map(joint).collect(),
                slots: Vec::new(),
            }),
            hidden_joints: vec![0],
            ..ScenePiece::default()
        };
        let scene = SceneFile {
            pieces: vec![piece],
            ..SceneFile::default()
        };
        Actor {
            scene: Arc::new(scene),
            ..moving_actor(false)
        }
    }

    #[test]
    fn a_branch_ends_with_its_first_children() {
        let actor = still_actor(&[None, Some(0), Some(1), Some(1), Some(0), Some(4)]);
        assert_eq!(actor.branch_end(0), Some(2));
        assert_eq!(actor.branch_end(1), Some(5));
        assert_eq!(actor.branch_end(2), None);
    }

    #[test]
    fn what_a_joint_holds_stays_beside_it() {
        let mut carrier = still_actor(&[None]);
        carrier.translation = Some(Vec3::X);
        carrier.rotation = Some(Vec3::Y * 90.0);
        let mut held = still_actor(&[None]);
        held.follow(&carrier, 0, Affine3A::from_translation(Vec3::X * 2.0));
        let place = held.place();
        assert!(place.distance(Vec3::new(1.0, 0.0, -2.0)) < 1e-4, "{place}");
        held.follow(&carrier, 0, Affine3A::IDENTITY);
        assert!(held.place().distance(Vec3::X) < 1e-4);
    }

    #[test]
    fn a_joint_is_found_by_its_slot() {
        let mut actor = still_actor(&[None, Some(0), Some(1)]);
        let mut scene = SceneFile::clone(&actor.scene);
        Arc::make_mut(&mut scene.pieces[0].skeleton).slots = vec![0, 2, 1];
        actor.scene = Arc::new(scene);
        assert_eq!(
            [1, 2, 3].map(|slot| actor.joint_in_slot(slot)),
            [Some(2), Some(1), None]
        );
    }

    #[test]
    fn what_is_hidden_can_be_shown() {
        let mut actor = still_actor(&[None]);
        assert!(!actor.is_shown());
        actor.shows_hidden = true;
        assert!(actor.is_shown());
    }

    #[test]
    fn a_joint_that_is_left_out_shows_nothing() {
        let mut actor = still_actor(&[None]);
        actor.shows_hidden = true;
        actor.left_out = vec![0, 5];
        assert!(!actor.is_shown());
    }

    #[test]
    fn a_repeated_movement_starts_again() {
        let mut actor = moving_actor(true);
        actor.advance().expect("nothing fails");
        actor.advance().expect("nothing fails");
        assert_eq!(actor.frame, 1.0);
    }
}
