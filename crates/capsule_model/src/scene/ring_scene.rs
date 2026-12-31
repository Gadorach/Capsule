use std::f32::consts::TAU;

use glam::{Vec2, Vec3};

use super::picture_scene::picture_material;
use super::{FlatPiece, PictureAnchor, SceneFile, flat_scene};
use crate::material::{BlendMode, ColourSource, Material};
use crate::mesh::{FaceCulling, JOINTS_PER_VERTEX, Mesh, Vertex};
use crate::texture::TextureImage;

/// Corners of the two triangles between two upright edges, clockwise seen from outside.
const TRIANGLES: [u32; 6] = [0, 2, 1, 1, 2, 3];
const EDGE_VERTICES: u32 = 2;
/// Most of a turn that a flat part of the ring takes.
const LONGEST_STEP: f32 = TAU / 48.0;
const HALF: f32 = 0.5;
const WHOLE_WEIGHT: [f32; JOINTS_PER_VERTEX] = [1.0, 0.0, 0.0, 0.0];

/// A ring that a picture goes around.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RingShape {
    /// From its middle to the picture, in units.
    pub radius: u32,
    /// Least room between the picture and itself again, along the ring.
    pub gap: u32,
    /// What the colours of the picture are multiplied by outside the ring, at its top then at its bottom.
    pub outside: [[u8; 3]; 2],
    /// The same inside the ring, where its far side shows the picture the wrong way round.
    pub inside: [[u8; 3]; 2],
}

impl RingShape {
    /// How many times a picture of some width goes around, and the radius where it does at least once.
    fn holding(self, width: f32) -> (usize, f32) {
        let room = width + self.gap as f32;
        let radius = self.radius as f32;
        let times = libm::floorf(TAU * radius / room).max(1.0);
        (times as usize, radius.max(room / TAU))
    }
}

impl SceneFile {
    /// A scene whose only piece is a ring that a picture goes around as many times as it can, `density` pixels being as large as a unit.
    #[must_use]
    pub fn ring(picture: TextureImage, density: f32, shape: RingShape) -> Self {
        let size = picture.counted_size() / density;
        let whole = FlatPiece {
            size,
            anchor: PictureAnchor::Middle,
            corners: [Vec2::ZERO, Vec2::ONE],
            material: 0,
        };
        let material = Material {
            colour_source: ColourSource::Vertex,
            ..picture_material(BlendMode::Alpha, 0)
        };
        let mut scene = flat_scene(&[whole], vec![material], vec![picture]);
        // The inside is seen behind the outside, which is drawn over it.
        let sides = [
            (FaceCulling::Front, shape.inside),
            (FaceCulling::Back, shape.outside),
        ];
        let mesh = scene.model.meshes.remove(0);
        scene.model.meshes = sides
            .map(|(culling, colours)| {
                let (vertices, indices) = strips(size, shape, colours);
                Mesh {
                    culling,
                    vertices,
                    indices,
                    ..mesh.clone()
                }
            })
            .into();
        scene
    }
}

/// The corners and the triangles of each picture around the ring, the first one being in the middle of its front.
fn strips(size: Vec2, shape: RingShape, colours: [[u8; 3]; 2]) -> (Vec<Vertex>, Vec<u32>) {
    let colours = colours.map(|colour| (Vec3::from(colour.map(f32::from)) / f32::from(u8::MAX)).extend(1.0));
    let (times, radius) = shape.holding(size.x);
    let width = size.x / radius;
    let steps = libm::ceilf(width / LONGEST_STEP).max(1.0) as u32;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for time in 0..times {
        let middle = TAU * time as f32 / times as f32;
        let first = vertices.len() as u32;
        for step in 0..=steps {
            let across = step as f32 / steps as f32;
            let angle = middle + (across - HALF) * width;
            let normal = Vec3::new(libm::sinf(angle), 0.0, libm::cosf(angle));
            vertices.extend(
                [(0.0, colours[0]), (1.0, colours[1])].map(|(down, colour)| Vertex {
                    position: (normal * radius).with_y((HALF - down) * size.y),
                    normal,
                    coordinates: Vec2::new(across, down),
                    colour,
                    joints: [0; JOINTS_PER_VERTEX],
                    weights: WHOLE_WEIGHT,
                }),
            );
        }
        indices.extend(
            (0..steps).flat_map(|step| TRIANGLES.map(|corner| first + step * EDGE_VERTICES + corner)),
        );
    }
    (vertices, indices)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DENSITY: f32 = 2.0;
    const YELLOW: [u8; 3] = [255, 255, 0];
    const BLUE: [u8; 3] = [0, 0, 255];

    fn ring(radius: u32, gap: u32) -> SceneFile {
        let shape = RingShape {
            radius,
            gap,
            outside: [YELLOW, [0; 3]],
            inside: [BLUE, [0; 3]],
        };
        SceneFile::ring(TextureImage::new(40, 16, Vec::new()), DENSITY, shape)
    }

    #[test]
    fn a_picture_goes_around_as_many_times_as_it_can() {
        let ends = |scene: &SceneFile| {
            let places = scene.model.meshes[0].vertices.iter();
            places.filter(|vertex| vertex.coordinates == Vec2::ZERO).count()
        };
        // The way around is 125 units long, and the picture 20.
        assert_eq!(ends(&ring(20, 0)), 6);
        assert_eq!(ends(&ring(20, 12)), 3);
        assert_eq!(ends(&ring(1, 0)), 1);
    }

    #[test]
    fn a_ring_is_as_high_as_its_picture_and_as_wide_as_it_is_asked() {
        let scene = ring(20, 5);
        assert_eq!(scene.model.meshes.len(), 2);
        for vertex in &scene.model.meshes[0].vertices {
            assert_eq!(vertex.position.y.abs(), 4.0);
            assert!((vertex.position.with_y(0.0).length() - 20.0).abs() < 1e-3);
        }
    }

    #[test]
    fn the_outside_of_a_ring_is_read_from_the_left_to_the_right() {
        let scene = ring(20, 5);
        let [inside, outside] = &scene.model.meshes[..] else {
            panic!("a ring has two sides");
        };
        assert_eq!(
            (inside.culling, outside.culling),
            (FaceCulling::Front, FaceCulling::Back)
        );
        let top = |mesh: &Mesh| mesh.vertices[0].colour.truncate();
        assert_eq!((top(inside), top(outside)), (Vec3::Z, Vec3::new(1.0, 1.0, 0.0)));
        assert_eq!(outside.vertices[1].colour.truncate(), Vec3::ZERO);
        let [left, _, right, _] = outside.vertices[..4] else {
            panic!("a picture has more than an edge");
        };
        assert!(left.position.x < right.position.x && left.coordinates.x < right.coordinates.x);
        let corners = [0, 1, 2].map(|corner| outside.vertices[outside.indices[corner] as usize].position);
        let facing = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        // The triangles are clockwise seen from the side they face.
        assert!(facing.dot(outside.vertices[0].normal) < 0.0);
    }

    #[test]
    fn a_picture_wider_than_the_way_around_makes_the_ring_wider() {
        let scene = ring(1, 0);
        let radius = scene.model.meshes[0].vertices[0].position.with_y(0.0).length();
        assert!((radius * TAU - 20.0).abs() < 1e-3);
    }
}
