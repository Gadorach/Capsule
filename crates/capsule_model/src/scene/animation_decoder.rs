use super::{LayerAnimation, MaterialAnimation, PieceAnimation, ScenePath, VisibilityTracks};
use crate::DecodeError;
use crate::animation::{
    Interpolation, JointTracks, Keyframe, Track, VectorTrack, animation_length, decode_tracks,
};
use crate::material::TextureSource;
use crate::model::ModelDecoder;
use crate::skeleton::{JOINT_CHILD, JOINT_NEXT};

pub(super) const ANIMATION_CHILD: usize = 0x00;
pub(super) const ANIMATION_NEXT: usize = 0x04;
pub(super) const ANIMATION_CONTENT: usize = 0x08;

const JOINT_OBJECTS: usize = 0x10;
const OBJECT_NEXT: usize = 0x04;
const OBJECT_MATERIAL: usize = 0x08;

const OBJECT_POLYGONS: usize = 0x0c;
const POLYGON_NEXT: usize = 0x04;

pub(super) const SHAPE_NEXT: usize = 0x00;
pub(super) const SHAPE_CONTENT: usize = 0x04;

pub(super) const MATERIAL_NEXT: usize = 0x00;
pub(super) const MATERIAL_TRACKS: usize = 0x04;
pub(super) const MATERIAL_TEXTURES: usize = 0x08;

pub(super) const TEXTURE_NEXT: usize = 0x00;
pub(super) const TEXTURE_NUMBER: usize = 0x04;
pub(super) const TEXTURE_TRACKS: usize = 0x08;
pub(super) const TEXTURE_IMAGES: usize = 0x0c;
const TEXTURE_PALETTES: usize = 0x10;
/// Number of a texture in the description of a material.
const LAYER_NUMBER: usize = 0x08;

const JOINT_PATH: u8 = 4;
pub(super) const JOINT_VISIBLE: u8 = 11;
pub(super) const JOINT_BRANCH_VISIBLE: u8 = 12;

pub(super) const AMBIENT_RED: u8 = 1;
const AMBIENT_BLUE: u8 = 3;
pub(super) const DIFFUSE_RED: u8 = 4;
const DIFFUSE_BLUE: u8 = 6;
pub(super) const SPECULAR_RED: u8 = 7;
const SPECULAR_BLUE: u8 = 9;
pub(super) const TRANSPARENCY: u8 = 10;

pub(super) const IMAGE: u8 = 1;
pub(super) const TRANSLATION_ACROSS: u8 = 2;
const TRANSLATION_DOWN: u8 = 3;
pub(super) const SCALE_ACROSS: u8 = 4;
const SCALE_DOWN: u8 = 5;
pub(super) const ROTATION: u8 = 8;
pub(super) const AMOUNT: u8 = 9;
const PALETTE: u8 = 10;
pub(super) const CONSTANT_RED: u8 = 12;
const CONSTANT_BLUE: u8 = 14;
pub(super) const FIRST_REGISTER_RED: u8 = 16;
const FIRST_REGISTER_BLUE: u8 = 18;
pub(super) const SECOND_REGISTER_RED: u8 = 20;
const SECOND_REGISTER_BLUE: u8 = 22;

/// A joint and what one movement does to it, as positions in the file.
#[derive(Debug, Clone, Copy)]
pub(super) struct Branch {
    pub(super) joint: usize,
    pub(super) movement: Option<usize>,
    pub(super) materials: Option<usize>,
    pub(super) shapes: Option<usize>,
}

/// Decodes the movements of the pieces of a scene.
///
/// A movement is stored as a tree shaped like the joints of its piece.
pub(super) struct AnimationDecoder<'a, 'b> {
    pub(super) model: &'b mut ModelDecoder<'a>,
}

impl AnimationDecoder<'_, '_> {
    /// Decodes a movement of a piece from its first joint.
    pub(super) fn decode(&mut self, first: Branch) -> Result<PieceAnimation, DecodeError> {
        let archive = self.model.archive;
        let first_joint = self.model.skeleton.position(first.joint).unwrap_or_default();
        let mut animation = PieceAnimation::default();
        let mut pending = vec![first];
        while let Some(branch) = pending.pop() {
            if let Some(joint) = self.model.skeleton.position(branch.joint) {
                self.decode_movement(&mut animation, joint - first_joint, branch.movement)?;
            }
            self.decode_materials(&mut animation, branch)?;
            self.decode_shapes(&mut animation, branch)?;
            let below =
                |offset: Option<usize>, field| offset.and_then(|offset| archive.pointer(offset + field));
            for (joint_field, animation_field) in
                [(JOINT_NEXT, ANIMATION_NEXT), (JOINT_CHILD, ANIMATION_CHILD)]
            {
                // The neighbours of the first joint belong to no piece.
                if joint_field == JOINT_NEXT && branch.joint == first.joint {
                    continue;
                }
                let next = Branch {
                    joint: match archive.pointer(branch.joint + joint_field) {
                        Some(joint) => joint,
                        None => continue,
                    },
                    movement: below(branch.movement, animation_field),
                    materials: below(branch.materials, animation_field),
                    shapes: below(branch.shapes, animation_field),
                };
                if next.movement.is_some() || next.materials.is_some() || next.shapes.is_some() {
                    pending.push(next);
                }
            }
        }
        Ok(animation)
    }

    fn decode_movement(
        &self,
        animation: &mut PieceAnimation,
        joint: usize,
        movement: Option<usize>,
    ) -> Result<(), DecodeError> {
        let archive = self.model.archive;
        let Some(content) = movement.and_then(|movement| archive.pointer(movement + ANIMATION_CONTENT))
        else {
            return Ok(());
        };
        animation.length = animation.length.max(animation_length(archive, content)?);
        let mut visibility = VisibilityTracks::default();
        let mut others = Vec::new();
        for (channel, track) in decode_tracks(archive, content)? {
            match channel {
                JOINT_PATH => {
                    if let Some(path) = ScenePath::read(archive, content, track)? {
                        animation.paths.insert(joint, path);
                    }
                }
                JOINT_VISIBLE => visibility.joint = track,
                JOINT_BRANCH_VISIBLE => visibility.branch = track,
                _ => others.push((channel, track)),
            }
        }
        if visibility != VisibilityTracks::default() {
            animation.visibility.insert(joint, visibility);
        }
        let tracks = JointTracks::from_channels(others);
        if tracks != JointTracks::default() {
            animation.joints.insert(joint, tracks);
        }
        Ok(())
    }

    fn decode_materials(
        &mut self,
        animation: &mut PieceAnimation,
        branch: Branch,
    ) -> Result<(), DecodeError> {
        let archive = self.model.archive;
        let mut next_object = archive.pointer(branch.joint + JOINT_OBJECTS);
        let mut next_change = branch
            .materials
            .and_then(|materials| archive.pointer(materials + ANIMATION_CONTENT));
        while let (Some(object), Some(change)) = (next_object, next_change) {
            let material = archive.pointer(object + OBJECT_MATERIAL);
            if let Some(material) = material {
                let (length, change) = self.decode_material(material, change)?;
                animation.length = animation.length.max(length);
                animation.materials.push(change);
            }
            next_object = archive.pointer(object + OBJECT_NEXT);
            next_change = archive.pointer(change + MATERIAL_NEXT);
        }
        Ok(())
    }

    fn decode_shapes(&self, animation: &mut PieceAnimation, branch: Branch) -> Result<(), DecodeError> {
        let archive = self.model.archive;
        let mut next_object = archive.pointer(branch.joint + JOINT_OBJECTS);
        let mut next_change = branch
            .shapes
            .and_then(|shapes| archive.pointer(shapes + ANIMATION_CONTENT));
        while let (Some(object), Some(change)) = (next_object, next_change) {
            let mut next_polygon = archive.pointer(object + OBJECT_POLYGONS);
            let mut next_shape = archive.pointer(change + SHAPE_CONTENT);
            while let (Some(polygon), Some(shape)) = (next_polygon, next_shape) {
                let content = archive.pointer(shape + SHAPE_CONTENT);
                if let (Some(mesh), Some(content)) = (self.model.mesh(polygon), content) {
                    animation.length = animation.length.max(animation_length(archive, content)?);
                    let track = decode_tracks(archive, content)?.into_iter().next();
                    animation.shapes.extend(track.map(|(_, track)| (mesh, track)));
                }
                next_polygon = archive.pointer(polygon + POLYGON_NEXT);
                next_shape = archive.pointer(shape + SHAPE_NEXT);
            }
            next_object = archive.pointer(object + OBJECT_NEXT);
            next_change = archive.pointer(change + SHAPE_NEXT);
        }
        Ok(())
    }

    /// Returns the length of the change and the change.
    fn decode_material(
        &mut self,
        material: usize,
        change: usize,
    ) -> Result<(f32, MaterialAnimation), DecodeError> {
        let archive = self.model.archive;
        let mut animation = MaterialAnimation {
            material: self.model.materials.material(Some(material))?,
            ..MaterialAnimation::default()
        };
        let mut length = 0.0_f32;
        if let Some(content) = archive.pointer(change + MATERIAL_TRACKS) {
            length = animation_length(archive, content)?;
            for (channel, track) in decode_tracks(archive, content)? {
                match channel {
                    AMBIENT_RED..=AMBIENT_BLUE => {
                        set_axis(&mut animation.ambient.channels, channel - AMBIENT_RED, track);
                    }
                    DIFFUSE_RED..=DIFFUSE_BLUE => {
                        set_axis(&mut animation.diffuse.channels, channel - DIFFUSE_RED, track);
                    }
                    SPECULAR_RED..=SPECULAR_BLUE => {
                        set_axis(&mut animation.specular.channels, channel - SPECULAR_RED, track);
                    }
                    TRANSPARENCY => animation.transparency = track,
                    _ => {}
                }
            }
        }
        let layers = self.model.materials.layer_offsets(material);
        let mut next = archive.pointer(change + MATERIAL_TEXTURES);
        while let Some(texture) = next {
            let number = archive.data().u32(texture + TEXTURE_NUMBER)?;
            if let Some(content) = archive.pointer(texture + TEXTURE_TRACKS) {
                length = length.max(animation_length(archive, content)?);
                for (position, &layer) in layers.iter().enumerate() {
                    if archive.data().u32(layer + LAYER_NUMBER)? == number {
                        animation
                            .layers
                            .push(self.decode_layer(position, layer, texture, content)?);
                    }
                }
            }
            next = archive.pointer(texture + TEXTURE_NEXT);
        }
        Ok((length, animation))
    }

    fn decode_layer(
        &mut self,
        position: usize,
        layer: usize,
        texture: usize,
        content: usize,
    ) -> Result<LayerAnimation, DecodeError> {
        let archive = self.model.archive;
        let mut animation = LayerAnimation::still(position, self.model.materials.placement(layer)?);
        let (mut images, mut palettes) = (Track::default(), Track::default());
        for (channel, track) in decode_tracks(archive, content)? {
            match channel {
                IMAGE => images = track,
                PALETTE => palettes = track,
                TRANSLATION_ACROSS..=TRANSLATION_DOWN => {
                    animation.translation[usize::from(channel - TRANSLATION_ACROSS)] = track;
                }
                SCALE_ACROSS..=SCALE_DOWN => {
                    animation.scale[usize::from(channel - SCALE_ACROSS)] = track;
                }
                ROTATION => animation.rotation = track,
                AMOUNT => animation.amount = track,
                CONSTANT_RED..=CONSTANT_BLUE => {
                    set_axis(&mut animation.constant.channels, channel - CONSTANT_RED, track);
                }
                FIRST_REGISTER_RED..=FIRST_REGISTER_BLUE => {
                    set_axis(
                        &mut animation.registers[0].channels,
                        channel - FIRST_REGISTER_RED,
                        track,
                    );
                }
                SECOND_REGISTER_RED..=SECOND_REGISTER_BLUE => {
                    set_axis(
                        &mut animation.registers[1].channels,
                        channel - SECOND_REGISTER_RED,
                        track,
                    );
                }
                _ => {}
            }
        }
        animation.image = self.decode_images(layer, texture, &images, &palettes)?;
        Ok(animation)
    }

    /// Decodes the images a texture shows one after the other, an image and its palette changing apart.
    fn decode_images(
        &mut self,
        layer: usize,
        texture: usize,
        images: &Track,
        palettes: &Track,
    ) -> Result<Track, DecodeError> {
        let archive = self.model.archive;
        let rest = self.model.materials.source(layer)?;
        let listed = |field: usize, index: Option<f32>| {
            let list = archive.pointer(texture + field)?;
            archive.pointer(list + index? as usize * size_of::<u32>())
        };
        let mut frames: Vec<f32> = images
            .keys
            .iter()
            .chain(&palettes.keys)
            .map(|key| key.frame)
            .collect();
        frames.sort_by(f32::total_cmp);
        frames.dedup();
        let mut keys = Vec::with_capacity(frames.len());
        for frame in frames {
            let source = TextureSource {
                image: listed(TEXTURE_IMAGES, images.sample(frame)).unwrap_or(rest.image),
                palette: listed(TEXTURE_PALETTES, palettes.sample(frame)).or(rest.palette),
            };
            keys.push(Keyframe {
                frame,
                value: self.model.materials.texture(source)? as f32,
                arriving: 0.0,
                leaving: 0.0,
                interpolation: Interpolation::Hold,
            });
        }
        Ok(Track { keys })
    }
}

fn set_axis(tracks: &mut VectorTrack, axis: u8, track: Track) {
    tracks.axes[usize::from(axis)] = track;
}
