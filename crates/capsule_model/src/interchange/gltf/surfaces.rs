use std::collections::BTreeMap;

use gltf::json::mesh::{Mode, Primitive, Semantic};
use gltf::json::validation::Checked::Valid;
use gltf::json::{Extras, Mesh as GltfMesh, Node};

use super::nodes::index;
use super::{GltfBuilder, NumberUse};
use crate::exchange::lit;
use crate::interchange::SceneExport;
use crate::interchange::scene_export::name_of;
use crate::interchange::written::{has_colours, seen_triangles};
use crate::mesh::Mesh;

impl GltfBuilder {
    /// Adds the surfaces that have triangles, each one under its own node.
    pub(in crate::interchange) fn add_surfaces(&mut self, export: &SceneExport) {
        for (position, mesh) in export.scene.model.meshes.iter().enumerate() {
            if mesh.indices.is_empty() {
                continue;
            }
            let name = name_of(&export.names.surfaces, position);
            let primitive = self.surface(export, mesh);
            let mesh_index = self.root.push(GltfMesh {
                extensions: None,
                extras: Extras::default(),
                name: name.clone(),
                primitives: vec![primitive],
                weights: None,
            });
            self.add_node(Node {
                mesh: Some(mesh_index),
                skin: Some(index(mesh.part)),
                name,
                ..Node::default()
            });
        }
    }

    fn surface(&mut self, export: &SceneExport, mesh: &Mesh) -> Primitive {
        let model = &export.scene.model;
        let corners = mesh.vertices.iter();
        let places: Vec<_> = corners.clone().map(|corner| corner.position.to_array()).collect();
        let normals: Vec<_> = corners.clone().map(|corner| corner.normal.to_array()).collect();
        let coordinates: Vec<_> = corners
            .clone()
            .map(|corner| corner.coordinates.to_array())
            .collect();
        let weights: Vec<_> = corners.clone().map(|corner| corner.weights).collect();
        let joints: Vec<_> = corners
            .clone()
            .map(|corner| {
                corner
                    .joints
                    .map(|joint| self.places.get(usize::from(joint)).copied().unwrap_or_default())
            })
            .collect();
        let mut attributes = BTreeMap::from([
            (
                Valid(Semantic::Positions),
                self.numbers(&places, NumberUse::Place),
            ),
            (
                Valid(Semantic::Normals),
                self.numbers(&normals, NumberUse::Corner),
            ),
            (
                Valid(Semantic::TexCoords(0)),
                self.numbers(&coordinates, NumberUse::Corner),
            ),
            (
                Valid(Semantic::Weights(0)),
                self.numbers(&weights, NumberUse::Corner),
            ),
            (Valid(Semantic::Joints(0)), self.joints(&joints)),
        ]);
        let material = model.materials.get(mesh.material);
        if has_colours(material) {
            // The format wants the amounts of light.
            let colours = corners.map(|corner| lit(corner.colour.truncate()).extend(corner.colour.w));
            let colours: Vec<_> = colours.map(|colour| colour.to_array()).collect();
            let colours = self.numbers(&colours, NumberUse::Corner);
            attributes.insert(Valid(Semantic::Colors(0)), colours);
        }
        let corners: Vec<_> = seen_triangles(mesh).flatten().collect();
        Primitive {
            attributes,
            extensions: None,
            extras: Extras::default(),
            indices: Some(self.corners(&corners)),
            material: material.map(|_| index(mesh.material)),
            mode: Valid(Mode::Triangles),
            targets: None,
        }
    }
}
