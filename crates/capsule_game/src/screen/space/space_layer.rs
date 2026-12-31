use capsule_content::definition::contents::LayerPlace;
use capsule_modelling::view::{Bounds, SightRay};
use glam::{Affine3A, Vec2, Vec3};

use super::{LayerFrame, LayerSpace, MainLayer, SpacePiece};
use crate::screen::ScreenPiece;

/// A layer of a screen in the world that all of them share.
#[derive(Debug, Clone, PartialEq)]
pub struct SpaceLayer {
    /// Which one it is.
    pub place: LayerPlace,
    /// Whether the screen shows it.
    pub is_visible: bool,
    /// Where its places are.
    pub space: LayerSpace,
    /// Where the places of its texts are, which are always flat on the screen.
    pub(in crate::screen) flat_space: LayerSpace,
    /// Whether it has a camera, instead of being flat.
    pub(super) has_camera: bool,
    /// From the axes of what it is seen from to the world.
    pub(super) camera: Affine3A,
    /// What its picture shows.
    pub(super) frame: LayerFrame,
    /// Its pieces, in the order they are drawn.
    pub pieces: Vec<SpacePiece>,
}

impl SpaceLayer {
    /// The corners of its picture in the world, when it shows `spread` times what the original does.
    pub fn corners(&self, spread: Vec2) -> [Vec3; 4] {
        let corners = self.frame.corners(spread);
        corners.map(|corner| self.camera.transform_point3(corner))
    }

    /// Where its camera is in the world, or nothing when it is flat.
    pub fn eye(&self) -> Option<Vec3> {
        self.has_camera.then(|| self.camera.translation.into())
    }

    /// The way it is looked at, in the world.
    pub fn ahead(&self) -> Vec3 {
        self.camera
            .transform_vector3(Vec3::NEG_Z)
            .normalize_or(Vec3::NEG_Z)
    }

    /// The box around what its picture shows on the original.
    pub fn picture_bounds(&self) -> Option<Bounds> {
        Bounds::of(self.corners(Vec2::ONE))
    }
}

/// A screen in the world that its layers share.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpaceScreen {
    /// The layers, in the order they are drawn.
    pub layers: Vec<SpaceLayer>,
    /// The layer whose world it is.
    pub main: Option<MainLayer>,
}

impl SpaceScreen {
    /// The layer the player sees the world from.
    pub fn main_layer(&self) -> Option<&SpaceLayer> {
        let main = self.main.as_ref()?;
        self.layers.iter().find(|layer| layer.place == main.place)
    }

    /// A piece, and the layer it is on.
    pub fn find(&self, piece: &ScreenPiece) -> Option<(&SpaceLayer, &SpacePiece)> {
        self.layers.iter().find_map(|layer| {
            let found = layer.pieces.iter().find(|other| other.piece == *piece)?;
            Some((layer, found))
        })
    }

    /// Where the first joint of a piece is in its layer, or its start when it is not there.
    pub fn root(&self, piece: &ScreenPiece) -> Affine3A {
        self.find(piece)
            .map_or(Affine3A::IDENTITY, |(_, piece)| piece.root)
    }

    /// The pieces that a line of sight meets on the layers that `is_seen` accepts, the last layer drawn first, then
    /// from the nearest to the farthest.
    pub fn hits(&self, ray: &SightRay, is_seen: impl Fn(&SpaceLayer) -> bool) -> Vec<&SpacePiece> {
        let layers = self.layers.iter().rev();
        let layers = layers.filter(|layer| layer.is_visible && is_seen(layer));
        let hits = layers.flat_map(|layer| {
            let pieces = layer.pieces.iter().rev();
            let mut hits: Vec<_> = pieces
                .filter(|piece| piece.is_opaque)
                .filter_map(|piece| Some((piece.distance(ray)?, piece)))
                .collect();
            hits.sort_by(|(first, _), (second, _)| first.total_cmp(second));
            hits.into_iter().map(|(_, piece)| piece)
        });
        hits.collect()
    }
}
