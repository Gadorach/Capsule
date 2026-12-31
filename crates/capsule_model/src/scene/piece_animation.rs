use std::borrow::Borrow;
use std::collections::BTreeMap;

use glam::Vec3;

use super::{MaterialAnimation, ScenePath, VisibilityTracks};
use crate::animation::{JointTracks, Track};
use crate::material::{Dye, Material, TexturePlacement};
use crate::mesh::{Mesh, Vertex};

/// One movement of a piece.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PieceAnimation {
    /// Moment of the last key, in frames.
    pub length: f32,
    /// Tracks of the joints that move, by position in the piece.
    pub joints: BTreeMap<usize, JointTracks>,
    /// Curves the joints follow, by position in the piece.
    pub paths: BTreeMap<usize, ScenePath>,
    /// When the joints are shown, by position in the piece.
    pub visibility: BTreeMap<usize, VisibilityTracks>,
    /// Form of the meshes that change shape, by position in the model.
    pub shapes: BTreeMap<usize, Track>,
    /// Changes of the materials.
    pub materials: Vec<MaterialAnimation>,
}

impl PieceAnimation {
    /// The frame a movement that starts again and again is at after some more frames.
    ///
    /// One that goes back stops at its first frame, and leaves it once it has come forward as much.
    #[must_use]
    pub fn advanced(&self, frame: f32, pace: f32) -> f32 {
        let next = frame + pace;
        if self.length > 0.0 && next >= self.length {
            next % self.length
        } else {
            next
        }
    }

    /// Where a joint is from its parent at a frame, `rest` being where it is when nothing moves it.
    #[must_use]
    pub fn translation(&self, joint: usize, frame: f32, rest: Vec3) -> Vec3 {
        let path = self.paths.get(&joint).and_then(|path| path.place(frame));
        let place = path.unwrap_or(rest);
        let tracks = self.joints.get(&joint);
        tracks.map_or(place, |tracks| tracks.translation.sample(frame, place))
    }

    /// The materials it changes, with the position of each one among those of the model.
    pub fn changed_materials<'a>(
        &'a self,
        materials: &'a [Material],
        frame: f32,
    ) -> impl Iterator<Item = (usize, Material)> + 'a {
        self.materials.iter().filter_map(move |animation| {
            let rest = materials.get(animation.material)?;
            Some((animation.material, animation.sample(frame, rest)))
        })
    }

    /// What it does to a material, if it changes it.
    #[must_use]
    pub fn material(&self, material: usize) -> Option<&MaterialAnimation> {
        let mut materials = self.materials.iter().rev();
        materials.find(|animation| animation.material == material)
    }

    /// What it does to a material, which is nothing when it did not change it yet.
    pub fn material_mut(&mut self, material: usize) -> &mut MaterialAnimation {
        let known = self
            .materials
            .iter()
            .rposition(|animation| animation.material == material);
        let place = known.unwrap_or_else(|| {
            let mut materials = self.materials.iter();
            let next = materials.position(|animation| animation.material > material);
            let place = next.unwrap_or(self.materials.len());
            let still = MaterialAnimation {
                material,
                ..MaterialAnimation::default()
            };
            self.materials.insert(place, still);
            place
        });
        &mut self.materials[place]
    }

    /// Leaves out the materials and the textures that it does not change.
    pub fn drop_still_materials(&mut self) {
        self.materials.retain_mut(MaterialAnimation::drop_still_layers);
    }

    /// Does to a material what it does to another one, if it changes this one.
    pub fn copy_material(&mut self, from: usize, to: usize) {
        let copied = self.material(from);
        let copied = copied.filter(|animation| animation.properties().next().is_some());
        if let Some(copied) = copied.cloned() {
            *self.material_mut(to) = MaterialAnimation {
                material: to,
                ..copied
            };
            self.drop_still_materials();
        }
    }

    /// Follows a material that loses a texture: what is done to this one goes, and what is done to the next ones
    /// follows them.
    pub fn remove_layer(&mut self, material: usize, layer: usize) {
        let changes = self.material(material);
        if changes.is_some_and(|animation| animation.changes_from(layer)) {
            self.material_mut(material).remove_layer(layer);
            self.drop_still_materials();
        }
    }

    /// Follows a material whose textures may be placed in another way.
    ///
    /// `placement` is how a texture is placed when it does not move, from its position, if the material has it.
    pub fn place_layers(&mut self, material: usize, placement: impl Fn(usize) -> Option<TexturePlacement>) {
        let changes = self.materials.iter_mut();
        let changes = changes.filter(|animation| animation.material == material);
        for layer in changes.flat_map(|animation| &mut animation.layers) {
            layer.rest = placement(layer.layer).unwrap_or(layer.rest);
        }
    }

    /// Dyes the materials it changes, `rest` being those of the model before the dyes.
    pub(super) fn dye(&mut self, rest: &[Material], dyes: &[Dye]) {
        for animation in &mut self.materials {
            if let Some(rest) = rest.get(animation.material) {
                animation.dye(rest, dyes);
            }
        }
    }

    /// Vertices of the meshes that change shape, with the position of each mesh in the model.
    #[must_use]
    pub fn changed_vertices<M: Borrow<Mesh>>(&self, meshes: &[M], frame: f32) -> Vec<(usize, Vec<Vertex>)> {
        let shapes = self.shapes.iter();
        shapes
            .filter_map(|(&position, track)| {
                let mesh = meshes.get(position)?.borrow();
                let places = mesh.shapes.blend(track.sample(frame)?);
                let vertices = mesh.vertices.iter().zip(places);
                let changed = vertices.map(|(&vertex, position)| Vertex { position, ..vertex });
                Some((position, changed.collect()))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use glam::{Vec2, Vec4};

    use super::*;
    use crate::animation::{Interpolation, Keyframe};
    use crate::mesh::{FaceCulling, MeshShapes};
    use crate::scene::{LayerProperty, MaterialProperty};

    #[test]
    fn a_movement_starts_again_and_stops_when_it_goes_back() {
        let movement = PieceAnimation {
            length: 59.0,
            ..PieceAnimation::default()
        };
        assert_eq!(movement.advanced(50.0, 10.0), 1.0);
        assert_eq!(movement.advanced(2.0, -3.0), -1.0);
        assert_eq!(movement.advanced(-1.0, 3.0), 2.0);
    }

    #[test]
    fn the_materials_that_are_added_keep_their_order_and_leave_without_keys() {
        let mut movement = PieceAnimation::default();
        for material in [4, 1, 2, 4] {
            movement.material_mut(material);
        }
        let materials = movement.materials.iter().map(|animation| animation.material);
        assert_eq!(materials.collect::<Vec<_>>(), [1, 2, 4]);
        let rest = TexturePlacement::default();
        let animation = movement.material_mut(2);
        for layer in [1, 0, 1] {
            animation.layer_mut(layer, rest);
        }
        animation.layer_mut(1, rest).amount = Track {
            keys: vec![Keyframe {
                frame: 0.0,
                value: 1.0,
                arriving: 0.0,
                leaving: 0.0,
                interpolation: Interpolation::Hold,
            }],
        };
        movement.drop_still_materials();
        let [animation] = &movement.materials[..] else {
            panic!("a single material");
        };
        let amount = MaterialProperty::Layer {
            layer: 1,
            property: LayerProperty::Amount,
        };
        assert_eq!(animation.properties().collect::<Vec<_>>(), [amount]);
        assert_eq!((animation.material, animation.layers.len()), (2, 1));
        assert!(movement.material(2).is_some() && movement.material(1).is_none());
    }

    /// A key that holds a value.
    fn held(value: f32) -> Track {
        Track {
            keys: vec![Keyframe {
                frame: 0.0,
                value,
                arriving: 0.0,
                leaving: 0.0,
                interpolation: Interpolation::Hold,
            }],
        }
    }

    /// The amounts that a movement gives to the textures of a material, with their positions.
    fn amounts(movement: &PieceAnimation, material: usize) -> Vec<(usize, Option<f32>)> {
        let layers = movement.material(material).map(|animation| &animation.layers);
        let layers = layers.into_iter().flatten();
        layers
            .map(|layer| (layer.layer, layer.amount.sample(0.0)))
            .collect()
    }

    #[test]
    fn what_is_done_to_a_texture_follows_it_when_another_one_leaves() {
        let mut movement = PieceAnimation::default();
        let rest = TexturePlacement::default();
        for (layer, amount) in [(1, 1.0), (2, 2.0), (4, 4.0)] {
            movement.material_mut(3).layer_mut(layer, rest).amount = held(amount);
        }
        let other = movement.material_mut(5);
        other.diffuse.channels.axes[0] = held(1.0);
        other.layer_mut(0, rest);
        let before = movement.clone();
        // Nothing is done to the last texture nor after it.
        movement.remove_layer(3, 5);
        movement.remove_layer(5, 0);
        assert_eq!(movement, before);
        movement.remove_layer(3, 2);
        assert_eq!(amounts(&movement, 3), [(1, Some(1.0)), (3, Some(4.0))]);
        movement.remove_layer(3, 0);
        assert_eq!(amounts(&movement, 3), [(0, Some(1.0)), (2, Some(4.0))]);
        movement.remove_layer(3, 2);
        movement.remove_layer(3, 0);
        assert!(movement.material(3).is_none() && movement.material(5).is_some());
    }

    #[test]
    fn a_copy_of_a_material_changes_as_it_does() {
        let mut movement = PieceAnimation::default();
        let rest = TexturePlacement::default();
        movement.material_mut(2).layer_mut(1, rest).amount = held(0.5);
        movement.material_mut(4);
        let before = movement.clone();
        movement.copy_material(4, 9);
        movement.copy_material(3, 9);
        assert_eq!(movement, before);
        movement.copy_material(2, 9);
        assert_eq!(amounts(&movement, 9), [(1, Some(0.5))]);
        assert_eq!(amounts(&movement, 2), [(1, Some(0.5))]);
        let placed = TexturePlacement {
            translation: Vec2::ONE,
            ..rest
        };
        movement.place_layers(9, |layer| (layer == 1).then_some(placed));
        movement.place_layers(2, |_| None);
        let rests = [2, 9].map(|material| movement.material_mut(material).layers[0].rest);
        assert_eq!(rests, [rest, placed]);
    }

    #[test]
    fn a_mesh_whose_shape_changes_has_other_vertices_at_each_moment() {
        let vertex = Vertex {
            position: Vec3::ZERO,
            normal: Vec3::Y,
            coordinates: Vec2::ZERO,
            colour: Vec4::ONE,
            joints: [0; 4],
            weights: [1.0, 0.0, 0.0, 0.0],
        };
        let mesh = Mesh {
            part: 0,
            joint: 0,
            material: 0,
            culling: FaceCulling::None,
            vertices: vec![vertex],
            indices: Vec::new(),
            shapes: MeshShapes {
                forms: vec![vec![Vec3::ZERO], vec![Vec3::X * 2.0]],
            },
        };
        let key = |frame, value| Keyframe {
            frame,
            value,
            arriving: 0.0,
            leaving: 0.0,
            interpolation: Interpolation::Linear,
        };
        let track = Track {
            keys: vec![key(0.0, 0.0), key(10.0, 1.0)],
        };
        let meshes = [mesh.clone(), mesh];
        let movement = PieceAnimation {
            shapes: BTreeMap::from([(1, track)]),
            ..PieceAnimation::default()
        };
        let moved = Vertex {
            position: Vec3::X,
            ..vertex
        };
        assert_eq!(movement.changed_vertices(&meshes, 5.0), [(1, vec![moved])]);
        assert!(
            PieceAnimation::default()
                .changed_vertices(&meshes, 5.0)
                .is_empty()
        );
    }
}
