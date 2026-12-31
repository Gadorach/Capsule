use std::collections::HashMap;

use glam::{Vec2, Vec4};
use ufbx::{Mesh, MeshPart, Node, SkinDeformer, triangulate_face};

use super::materials::texture_of;
use super::nodes::named;
use super::{FbxReader, numbers};
use crate::exchange::{CornerKey, ExchangeCorner, ExchangeSurface, SurfaceBinding};
use crate::mesh::{CORNERS_PER_TRIANGLE, JOINTS_PER_VERTEX};

impl FbxReader {
    pub(super) fn surfaces(&self) -> Vec<ExchangeSurface> {
        let mut surfaces = Vec::new();
        for node in &self.scene.nodes {
            let Some(mesh) = &node.mesh else {
                continue;
            };
            let skin = mesh.skin_deformers.into_iter().next();
            let Some(bindings) = self.bindings(node, skin) else {
                continue;
            };
            let parts = mesh.material_parts.iter().filter(|part| part.num_triangles > 0);
            surfaces.extend(parts.map(|part| ExchangeSurface {
                name: named(&node.element.name),
                bindings: bindings.clone(),
                ..surface(node, mesh, part, skin)
            }));
        }
        surfaces
    }

    /// What moves a surface, or nothing when it is not in the scene.
    fn bindings(&self, node: &Node, skin: Option<&SkinDeformer>) -> Option<Vec<SurfaceBinding>> {
        let binding = |node: &Node, way: &ufbx::Matrix| {
            Some(SurfaceBinding {
                node: self.nodes.position(node)?,
                placement: self.nodes.spaces.of(node).transform() * numbers::transform(way),
            })
        };
        let own = binding(node, &node.geometry_to_node)?;
        let Some(skin) = skin.filter(|skin| !skin.clusters.is_empty()) else {
            return Some(vec![own]);
        };
        let clusters = skin.clusters.into_iter().map(|cluster| {
            let bone = cluster.bone_node.as_ref();
            bone.and_then(|bone| binding(bone, &cluster.geometry_to_bone))
                .unwrap_or(own)
        });
        Some(clusters.collect())
    }
}

/// The triangles of a mesh that share a material, each corner being kept once.
fn surface(node: &Node, mesh: &Mesh, part: &MeshPart, skin: Option<&SkinDeformer>) -> ExchangeSurface {
    let material = node.materials.get(part.index as usize);
    let set = material.and_then(|material| texture_of(material));
    let set = set.and_then(|texture| mesh.uv_sets.iter().find(|set| *set.name == *texture.uv_set));
    let coordinates = set.map_or(&mesh.vertex_uv, |set| &set.vertex_uv);
    let (normals, colours) = (&mesh.vertex_normal, &mesh.vertex_color);
    let corner = |index: usize| {
        let vertex = mesh.vertex_indices.get(index).map(|&vertex| vertex as usize);
        let (bindings, weights) = vertex
            .and_then(|vertex| influences(skin?, vertex))
            .unwrap_or(([0; _], ExchangeCorner::WHOLE_WEIGHT));
        let place = value(&mesh.vertices, &mesh.vertex_indices, index);
        let coordinates = value(&coordinates.values, &coordinates.indices, index).map(numbers::coordinates);
        let coordinates = coordinates.unwrap_or_default();
        ExchangeCorner {
            position: place.map(numbers::vector).unwrap_or_default(),
            normal: value(&normals.values, &normals.indices, index).map(numbers::vector),
            // The coordinates of a file go up.
            coordinates: Vec2::new(coordinates.x, 1.0 - coordinates.y),
            colour: value(&colours.values, &colours.indices, index).map_or(Vec4::ONE, numbers::colour),
            bindings,
            weights,
        }
    };
    let mut places: HashMap<CornerKey, u32> = HashMap::new();
    let mut corners = Vec::new();
    let mut indices = Vec::new();
    let mut triangles = vec![0; mesh.max_face_triangles * CORNERS_PER_TRIANGLE];
    let faces = part.face_indices.iter();
    for &face in faces.filter_map(|&face| mesh.faces.get(face as usize)) {
        let count = triangulate_face(&mut triangles, mesh, face) as usize;
        for &index in triangles.iter().take(count * CORNERS_PER_TRIANGLE) {
            let corner = corner(index as usize);
            let place = places.entry(corner.key()).or_insert_with(|| {
                corners.push(corner);
                corners.len() as u32 - 1
            });
            indices.push(*place);
        }
    }
    ExchangeSurface {
        name: None,
        material: material.map(|material| material.element.typed_id as usize),
        corners,
        indices,
        bindings: Vec::new(),
        is_coloured: colours.exists,
    }
}

/// What a corner has in a list, `indices` telling where.
fn value<T: Copy>(values: &[T], indices: &[u32], corner: usize) -> Option<T> {
    values.get(*indices.get(corner)? as usize).copied()
}

/// The strongest things that move a vertex, and their shares, or nothing when nothing does.
fn influences(
    skin: &SkinDeformer,
    vertex: usize,
) -> Option<([u16; JOINTS_PER_VERTEX], [f32; JOINTS_PER_VERTEX])> {
    let vertex = skin.vertices.get(vertex)?;
    let first = vertex.weight_begin as usize;
    // The strongest ones come first.
    let kept = skin.weights.get(first..first + vertex.num_weights as usize)?;
    let kept = kept.iter().take(JOINTS_PER_VERTEX);
    let total: f32 = kept.clone().map(|weight| weight.weight as f32).sum();
    let mut influences = ([0; JOINTS_PER_VERTEX], [0.0; JOINTS_PER_VERTEX]);
    for (place, weight) in kept.enumerate() {
        influences.0[place] = u16::try_from(weight.cluster_index).ok()?;
        influences.1[place] = weight.weight as f32 / total;
    }
    (total > 0.0).then_some(influences)
}
