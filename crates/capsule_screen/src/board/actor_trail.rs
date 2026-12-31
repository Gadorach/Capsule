use capsule_content::definition::trail::TrailDefinition;
use capsule_model::material::Material;
use capsule_model::mesh::{Mesh, Vertex};
use capsule_model::trail::{Ribbon, TrailCarrier, TrailPlaces};
use glam::{Affine3A, Vec3};

use super::{Actor, Shared};

/// Team of what leaves the trails of the screens.
const OWN_TEAM: usize = 0;

/// The last places of what an actor carries, that a ribbon goes through.
#[derive(Debug, Clone)]
pub struct ActorTrail {
    carrier: Shared<Actor>,
    definition: TrailDefinition,
    places: TrailPlaces,
    /// Where the carrier was in the last tick.
    last_place: Option<Vec3>,
    /// Vertices of the ribbon from its start, or none when it goes through nothing yet.
    vertices: Vec<Vertex>,
}

impl ActorTrail {
    /// The trail of an actor, which has gone nowhere yet.
    #[must_use]
    pub fn new(carrier: Shared<Actor>, definition: TrailDefinition) -> Self {
        Self {
            carrier,
            definition,
            places: TrailPlaces::default(),
            last_place: None,
            vertices: Vec::new(),
        }
    }

    /// Follows its carrier for one tick, `mesh` being the ribbon to be stretched, and tells where the ribbon starts.
    pub(super) fn follow(&mut self, mesh: &Mesh) -> Option<Vec3> {
        let joints = self.carrier.lock().pose().joints;
        let base = *joints.first()?;
        let place = Vec3::from(base.translation);
        let carrier = TrailCarrier {
            placement: joints.get(self.definition.joint).copied().unwrap_or(base),
            base,
            movement: place - self.last_place.unwrap_or(place),
        };
        self.last_place = Some(place);
        self.places.advance(&self.definition.shape(), carrier);
        let base = if self.definition.follows_unit {
            base
        } else {
            Affine3A::IDENTITY
        };
        let ribbon = Ribbon::through(&self.places.between(1.0), base, mesh)?;
        self.vertices = ribbon.vertices;
        Some(ribbon.start)
    }

    /// Vertices of its ribbon from its start, or none when it goes through nothing yet.
    #[must_use]
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }

    /// The surface of its ribbon, `rest` being the one of a ribbon that nothing paints.
    #[must_use]
    pub fn paint(&self, rest: &Material) -> Material {
        self.definition.paint(rest, OWN_TEAM, None)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use capsule_model::scene::{SceneFile, ScenePiece};
    use capsule_model::skeleton::{Joint, Skeleton};

    use super::*;
    use crate::board::ModelSource;

    #[test]
    fn a_ribbon_starts_where_its_carrier_is_and_ends_where_it_was() {
        let joint = Joint {
            parent: None,
            part: 0,
            translation: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            inverse_bind: Affine3A::IDENTITY,
        };
        let scene = SceneFile {
            pieces: vec![ScenePiece {
                skeleton: Arc::new(Skeleton {
                    joints: vec![joint],
                    slots: Vec::new(),
                }),
                ..ScenePiece::default()
            }],
            ..SceneFile::default()
        };
        let carrier = Shared::new(Actor::new(ModelSource::Plain, Arc::new(scene), 0));
        let text = "ends = [[-1, 0, 0], [1, 0, 0]]\nlength = 1\ncolour = [1, 1, 1, 1]\nopacity = 0.5\n";
        let definition = toml::from_str(text).expect("a valid trail");
        let mut trail = ActorTrail::new(carrier.clone(), definition);
        let ribbon = SceneFile::plain_ribbon();
        let mesh = &ribbon.model.meshes[0];
        assert_eq!(trail.follow(mesh), None);
        assert!(trail.vertices().is_empty());
        carrier.lock().translation = Some(Vec3::Z * 4.0);
        assert_eq!(trail.follow(mesh), Some(Vec3::new(-1.0, 0.0, 4.0)));
        let corners = [&trail.vertices()[0], &trail.vertices()[1], &trail.vertices()[65]];
        let corners = corners.map(|vertex| vertex.position);
        assert_eq!(corners[..2], [Vec3::ZERO, Vec3::X * 2.0]);
        assert!(
            corners[2].abs_diff_eq(Vec3::new(2.0, 0.0, -4.0), 0.2),
            "{}",
            corners[2]
        );
    }
}
