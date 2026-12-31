use capsule_modelling::view::{Bounds, SightRay};
use glam::{Affine3A, Vec3};

use crate::screen::ScreenPiece;

/// A piece of a screen in the world that its layers share.
#[derive(Debug, Clone, PartialEq)]
pub struct SpacePiece {
    /// Which one it is.
    pub piece: ScreenPiece,
    /// Its triangles.
    pub triangles: Vec<[Vec3; 3]>,
    /// Place of its first joint in its layer, with its turn and its size.
    pub root: Affine3A,
    /// Place of its first joint in the world.
    pub pivot: Vec3,
    /// Whether it lets something be seen of it.
    pub is_opaque: bool,
}

impl SpacePiece {
    /// The box around it, its pivot being inside when nothing of it is drawn.
    pub fn bounds(&self) -> Bounds {
        let places = self.triangles.iter().flatten().copied();
        Bounds::of(places).unwrap_or(Bounds {
            minimum: self.pivot,
            maximum: self.pivot,
        })
    }

    /// Distance to where a line of sight meets it, if it does.
    pub fn distance(&self, ray: &SightRay) -> Option<f32> {
        let triangles = self.triangles.iter();
        let hits = triangles.filter_map(|corners| ray.triangle_distance(*corners));
        hits.min_by(f32::total_cmp)
    }
}
