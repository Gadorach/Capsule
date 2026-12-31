//! A stage for the tests.

use capsule_content::definition::StageBounds;
use capsule_model::collision::{CollisionMesh, CollisionTriangle};
use glam::Vec3;

use super::{Arena, ArenaMargins, ArenaSurfaces};

/// A floor that rises by a share of the way towards X, and by another one of the way towards Z.
pub(crate) fn slope(sideways: f32, ahead: f32) -> Arena {
    let corner = |x: f32, z: f32| Vec3::new(x, x * sideways + z * ahead, z);
    let floor = CollisionTriangle {
        corners: [corner(-500.0, -500.0), corner(500.0, -500.0), corner(0.0, 1000.0)],
        normal: Vec3::new(-sideways, 1.0, -ahead).normalize(),
    };
    Arena::new(ArenaSurfaces {
        floor: CollisionMesh::new(vec![floor]),
        walls: CollisionMesh::default(),
        ceiling: CollisionMesh::default(),
        bounds: StageBounds {
            minimum: [-500.0; 3],
            maximum: [500.0; 3],
        },
        margins: ArenaMargins {
            units: 0.0,
            shots: 50.0,
            lowest_shot: -200.0,
            hanging_wall: -0.5,
        },
    })
}

/// Two floors, at the heights 0 and 100, and a wall from 100 to 200 that faces the middle.
pub(crate) fn two_floors() -> Arena {
    let floor = |height: f32| CollisionTriangle {
        corners: [
            Vec3::new(-500.0, height, -500.0),
            Vec3::new(500.0, height, -500.0),
            Vec3::new(0.0, height, 1000.0),
        ],
        normal: Vec3::Y,
    };
    let wall = CollisionTriangle {
        corners: [
            Vec3::new(400.0, 100.0, -500.0),
            Vec3::new(400.0, 100.0, 500.0),
            Vec3::new(400.0, 200.0, 0.0),
        ],
        normal: Vec3::NEG_X,
    };
    Arena::new(ArenaSurfaces {
        floor: CollisionMesh::new(vec![floor(0.0), floor(100.0)]),
        walls: CollisionMesh::new(vec![wall]),
        ceiling: CollisionMesh::default(),
        bounds: StageBounds {
            minimum: [-500.0, -100.0, -500.0],
            maximum: [500.0, 300.0, 500.0],
        },
        margins: ArenaMargins {
            units: 0.0,
            shots: 50.0,
            lowest_shot: -200.0,
            hanging_wall: -0.5,
        },
    })
}

/// A wall that faces X, from the ground to the height 200.
pub(crate) fn wall() -> CollisionTriangle {
    CollisionTriangle {
        corners: [
            Vec3::new(0.0, 0.0, -100.0),
            Vec3::new(0.0, 0.0, 100.0),
            Vec3::new(0.0, 200.0, 0.0),
        ],
        normal: Vec3::X,
    }
}

/// A room with the wall, a floor at the height 0 and a ceiling at the height 150.
pub(crate) fn room() -> Arena {
    let level = |height: f32, normal: Vec3| CollisionTriangle {
        corners: [
            Vec3::new(-500.0, height, -500.0),
            Vec3::new(500.0, height, -500.0),
            Vec3::new(0.0, height, 1000.0),
        ],
        normal,
    };
    Arena::new(ArenaSurfaces {
        floor: CollisionMesh::new(vec![level(0.0, Vec3::Y)]),
        walls: CollisionMesh::new(vec![wall()]),
        ceiling: CollisionMesh::new(vec![level(150.0, Vec3::NEG_Y)]),
        bounds: StageBounds {
            minimum: [-500.0, -100.0, -500.0],
            maximum: [500.0, 300.0, 500.0],
        },
        margins: ArenaMargins {
            units: 0.0,
            shots: 0.0,
            lowest_shot: -100.0,
            hanging_wall: -0.5,
        },
    })
}
