use super::animation_decoder::{
    AMBIENT_RED, AMOUNT, ANIMATION_CHILD, ANIMATION_CONTENT, ANIMATION_NEXT, CONSTANT_RED, DIFFUSE_RED,
    FIRST_REGISTER_RED, IMAGE, JOINT_BRANCH_VISIBLE, JOINT_VISIBLE, MATERIAL_NEXT, MATERIAL_TEXTURES,
    MATERIAL_TRACKS, ROTATION, SCALE_ACROSS, SECOND_REGISTER_RED, SHAPE_CONTENT, SHAPE_NEXT, SPECULAR_RED,
    TEXTURE_IMAGES, TEXTURE_NEXT, TEXTURE_NUMBER, TEXTURE_TRACKS, TRANSLATION_ACROSS, TRANSPARENCY,
};
use super::decode::{SET_MATERIALS, SET_MOVEMENTS, SET_ROOT, SET_SHAPES};
use super::written_joint::WrittenJoint;
use super::written_object::WrittenObject;
use super::{LayerAnimation, MaterialAnimation, PieceAnimation, ScenePath};
use crate::animation::{
    Interpolation, JointTracks, Keyframe, Track, VectorTrack, encode_still, encode_tracks,
};
use crate::hsd::ArchiveWriter;

const SET_SIZE: usize = 0x10;
const JOINT_CHANGE_SIZE: usize = 0x14;
const TREE_SIZE: usize = 0x0c;
const MATERIAL_CHANGE_SIZE: usize = 0x10;
const TEXTURE_CHANGE_SIZE: usize = 0x18;
const SHAPE_CHANGE_SIZE: usize = 0x08;
/// How many images a texture shows one after the other.
const TEXTURE_IMAGE_COUNT: usize = 0x14;
/// Number of what goes from a form of a surface to the next one.
const SHAPE: u8 = 1;

/// A piece whose joints and surfaces are already written.
#[derive(Debug, Clone, Copy)]
pub(crate) struct WrittenPiece<'a> {
    /// Its joints, the first one carrying the others.
    pub(crate) joints: &'a [WrittenJoint],
    /// Where the images of the model are.
    pub(crate) images: &'a [usize],
}

impl WrittenPiece<'_> {
    /// Writes a piece with its movements, whose places are told after its own one.
    pub(crate) fn encode(
        &self,
        writer: &mut ArchiveWriter,
        movements: &[&PieceAnimation],
    ) -> (usize, Vec<usize>) {
        let of_joints: Vec<_> = movements
            .iter()
            .map(|movement| self.encode_joints(writer, movement))
            .collect();
        let has_materials = movements.iter().any(|movement| !movement.materials.is_empty());
        let has_shapes = movements.iter().any(|movement| !movement.shapes.is_empty());
        let materials = has_materials.then(|| self.lists(writer, movements, Self::encode_materials));
        let shapes = has_shapes.then(|| self.lists(writer, movements, Self::encode_shapes));
        let set = writer.structure(SET_SIZE);
        writer.point_to_any(set + SET_ROOT, self.joints.first().map(|joint| joint.place));
        if !of_joints.is_empty() {
            let list = writer.list(&of_joints);
            writer.point(set + SET_MOVEMENTS, list);
        }
        writer.point_to_any(set + SET_MATERIALS, materials);
        writer.point_to_any(set + SET_SHAPES, shapes);
        (set, of_joints)
    }

    /// Writes one tree for each movement, those that do nothing having an empty one, as a list ends where it has none.
    fn lists(
        &self,
        writer: &mut ArchiveWriter,
        movements: &[&PieceAnimation],
        encode: fn(&Self, &mut ArchiveWriter, &PieceAnimation) -> usize,
    ) -> usize {
        let trees = movements.iter().map(|movement| encode(self, writer, movement));
        let trees: Vec<_> = trees.collect();
        writer.list(&trees)
    }

    fn encode_joints(&self, writer: &mut ArchiveWriter, movement: &PieceAnimation) -> usize {
        let mut length = Some(movement.length).filter(|length| *length > 0.0);
        self.tree(writer, JOINT_CHANGE_SIZE, |writer, joint| {
            let position = joint.position?;
            let still = JointTracks::default();
            let tracks = movement.joints.get(&position).unwrap_or(&still);
            let path = movement.paths.get(&position);
            let path = path.map(|path| along(path, movement.length, tracks));
            let tracks = path.as_ref().unwrap_or(tracks);
            let shown = movement.visibility.get(&position);
            let shown = shown.into_iter().flat_map(|shown| {
                [
                    (JOINT_VISIBLE, &shown.joint),
                    (JOINT_BRANCH_VISIBLE, &shown.branch),
                ]
            });
            let tracks: Vec<_> = tracks.channels().chain(shown).collect();
            let content = encode_tracks(writer, movement.length, &tracks);
            // The first joint tells how long the movement is, even when it does not move.
            let first = length.take();
            content.or_else(|| Some(encode_still(writer, first?)))
        })
    }

    fn encode_materials(&self, writer: &mut ArchiveWriter, movement: &PieceAnimation) -> usize {
        self.tree(writer, TREE_SIZE, |writer, joint| {
            let change = |object: &WrittenObject| movement.material(object.material);
            if joint.objects.iter().all(|object| change(object).is_none()) {
                return None;
            }
            let changes = joint.objects.iter().map(|object| {
                let content =
                    change(object).map(|change| self.encode_material(writer, movement.length, change));
                content.unwrap_or_else(|| writer.structure(MATERIAL_CHANGE_SIZE))
            });
            let changes: Vec<_> = changes.collect();
            writer.chain(&changes, MATERIAL_NEXT)
        })
    }

    fn encode_material(&self, writer: &mut ArchiveWriter, length: f32, change: &MaterialAnimation) -> usize {
        let colours = [
            (AMBIENT_RED, &change.ambient),
            (DIFFUSE_RED, &change.diffuse),
            (SPECULAR_RED, &change.specular),
        ];
        let tracks = colours
            .into_iter()
            .flat_map(|(first, colour)| axes(first, &colour.channels));
        let tracks: Vec<_> = tracks.chain([(TRANSPARENCY, &change.transparency)]).collect();
        let tracks = encode_tracks(writer, length, &tracks);
        let layers = change.layers.iter();
        let layers = layers.filter_map(|layer| self.encode_layer(writer, length, layer));
        let layers: Vec<_> = layers.collect();
        let layers = writer.chain(&layers, TEXTURE_NEXT);
        let structure = writer.structure(MATERIAL_CHANGE_SIZE);
        writer.point_to_any(structure + MATERIAL_TRACKS, tracks);
        writer.point_to_any(structure + MATERIAL_TEXTURES, layers);
        structure
    }

    fn encode_layer(
        &self,
        writer: &mut ArchiveWriter,
        length: f32,
        change: &LayerAnimation,
    ) -> Option<usize> {
        let mut shown = Vec::new();
        let mut images = change.image.clone();
        for key in &mut images.keys {
            let image = key.value as usize;
            let known = shown.iter().position(|shown| *shown == image);
            let place = known.unwrap_or_else(|| {
                shown.push(image);
                shown.len() - 1
            });
            key.value = place as f32;
        }
        let [first, second] = &change.registers;
        let mut tracks = vec![
            (IMAGE, &images),
            (ROTATION, &change.rotation),
            (AMOUNT, &change.amount),
        ];
        tracks.extend((TRANSLATION_ACROSS..).zip(&change.translation));
        tracks.extend((SCALE_ACROSS..).zip(&change.scale));
        tracks.extend(axes(CONSTANT_RED, &change.constant.channels));
        tracks.extend(axes(FIRST_REGISTER_RED, &first.channels));
        tracks.extend(axes(SECOND_REGISTER_RED, &second.channels));
        let tracks = encode_tracks(writer, length, &tracks)?;
        let structure = writer.structure(TEXTURE_CHANGE_SIZE);
        writer.set(structure + TEXTURE_NUMBER, (change.layer as u32).to_be_bytes());
        writer.point(structure + TEXTURE_TRACKS, tracks);
        let shown: Vec<_> = shown
            .iter()
            .filter_map(|image| self.images.get(*image).copied())
            .collect();
        if !shown.is_empty() {
            let list = writer.list(&shown);
            writer.point(structure + TEXTURE_IMAGES, list);
            writer.set(
                structure + TEXTURE_IMAGE_COUNT,
                (shown.len() as u16).to_be_bytes(),
            );
        }
        Some(structure)
    }

    fn encode_shapes(&self, writer: &mut ArchiveWriter, movement: &PieceAnimation) -> usize {
        self.tree(writer, TREE_SIZE, |writer, joint| {
            let track = |surface: &usize| movement.shapes.get(surface);
            let mut surfaces = joint.objects.iter().flat_map(|object| &object.surfaces);
            surfaces.find_map(track)?;
            let mut objects = Vec::with_capacity(joint.objects.len());
            for object in &joint.objects {
                let changes = object.surfaces.iter().map(|surface| {
                    let change = track(surface);
                    let tracks =
                        change.and_then(|track| encode_tracks(writer, movement.length, &[(SHAPE, track)]));
                    let structure = writer.structure(SHAPE_CHANGE_SIZE);
                    writer.point_to_any(structure + SHAPE_CONTENT, tracks);
                    structure
                });
                let changes: Vec<_> = changes.collect();
                let first = writer.chain(&changes, SHAPE_NEXT);
                let structure = writer.structure(SHAPE_CHANGE_SIZE);
                writer.point_to_any(structure + SHAPE_CONTENT, first);
                objects.push(structure);
            }
            writer.chain(&objects, SHAPE_NEXT)
        })
    }

    /// Writes a tree shaped like the joints, and tells where its first place is.
    fn tree(
        &self,
        writer: &mut ArchiveWriter,
        size: usize,
        mut content: impl FnMut(&mut ArchiveWriter, &WrittenJoint) -> Option<usize>,
    ) -> usize {
        let places: Vec<_> = self.joints.iter().map(|_| writer.structure(size)).collect();
        for (joint, place) in self.joints.iter().zip(&places) {
            let content = content(writer, joint);
            writer.point_to_any(place + ANIMATION_CONTENT, content);
            let children: Vec<_> = joint.children.iter().map(|child| places[*child]).collect();
            let first = writer.chain(&children, ANIMATION_NEXT);
            writer.point_to_any(place + ANIMATION_CHILD, first);
        }
        places.first().copied().unwrap_or_default()
    }
}

/// The tracks of X, Y and Z, or of red, green and blue, whose numbers follow one another.
fn axes(first: u8, vector: &VectorTrack) -> impl Iterator<Item = (u8, &Track)> {
    (first..).zip(&vector.axes)
}

/// The tracks of a joint that follows a curve, whose place at each frame has a key.
fn along(path: &ScenePath, length: f32, tracks: &JointTracks) -> JointTracks {
    let mut tracks = tracks.clone();
    let places = (0..=length.max(0.0).ceil() as u32).map(|frame| (frame as f32, path.place(frame as f32)));
    let places: Vec<_> = places
        .filter_map(|(frame, place)| Some((frame, place?)))
        .collect();
    for (axis, track) in tracks.translation.axes.iter_mut().enumerate() {
        if track.keys.is_empty() {
            let keys = places.iter().map(|(frame, place)| Keyframe {
                frame: *frame,
                value: place[axis],
                arriving: 0.0,
                leaving: 0.0,
                interpolation: Interpolation::Linear,
            });
            track.keys.extend(keys);
        }
    }
    tracks
}
