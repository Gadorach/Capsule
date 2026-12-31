use fbxcel::tree::v7400::NodeId;
use glam::{Affine3A, Vec3};

use super::fbx_builder::SCENE;
use super::nodes::bound;
use super::{FbxBuilder, WeldedSurface};
use crate::interchange::SceneExport;
use crate::interchange::scene_export::name_of;
use crate::interchange::written::{has_colours, seen_triangles};
use crate::mesh::Mesh;
use crate::skeleton::Joint;

const GEOMETRY_VERSION: i32 = 124;
const LIST_VERSION: i32 = 101;
const LAYER_VERSION: i32 = 100;
const SKIN_VERSION: i32 = 101;
const CLUSTER_VERSION: i32 = 100;

/// What each corner of a surface has: the kind of the list, the name of its values and of their numbers, the values.
struct CornerList {
    kind: &'static str,
    values: (&'static str, Vec<f64>),
    /// Which one of the values each corner has, when they are not one after the other.
    places: Option<(&'static str, Vec<i32>)>,
}

impl FbxBuilder {
    /// Adds the surfaces that have triangles, each one under its own node.
    pub(in crate::interchange) fn add_surfaces(&mut self, export: &SceneExport) {
        let mut nodes = Vec::new();
        for (position, mesh) in export.scene.model.meshes.iter().enumerate() {
            if mesh.indices.is_empty() {
                continue;
            }
            let name = name_of(&export.names.surfaces, position);
            let name = name.unwrap_or_else(|| format!("surface{position}"));
            let welded = WeldedSurface::new(mesh);
            let geometry = self.object(["Geometry", "Geometry"], &name, "Mesh");
            self.add_geometry(geometry.node, export, mesh, &welded);
            // The corners are placed as the scene is at rest.
            let rest = Joint {
                parent: None,
                part: mesh.part,
                translation: Vec3::ZERO,
                rotation: Vec3::ZERO,
                scale: Vec3::ONE,
                inverse_bind: Affine3A::IDENTITY,
            };
            let node = self.add_node(&name, "Mesh", &rest);
            self.connect(node.number, SCENE);
            self.connect(geometry.number, node.number);
            if let Some(material) = self.materials.get(mesh.material) {
                self.connect(*material, node.number);
            }
            self.add_skin(&name, geometry.number, export, &welded);
            nodes.push(node.number);
        }
        self.add_pose(export, &nodes);
    }

    fn add_geometry(&mut self, geometry: NodeId, export: &SceneExport, mesh: &Mesh, welded: &WeldedSurface) {
        let points = welded.points.iter().flat_map(|point| point.to_array());
        let points: Vec<_> = points.map(f64::from).collect();
        // The last corner of a face is the one that is negative.
        let faces = seen_triangles(mesh).flat_map(|corners| {
            let [first, second, third] = corners.map(|corner| signed(welded.corners[corner as usize]));
            [first, second, !third]
        });
        self.add(geometry, "GeometryVersion", GEOMETRY_VERSION);
        self.add(geometry, "Vertices", points);
        self.add(geometry, "PolygonVertexIndex", faces.collect::<Vec<i32>>());
        let corners: Vec<_> = seen_triangles(mesh).flatten().collect();
        let normals = corners
            .iter()
            .flat_map(|corner| mesh.vertices[*corner as usize].normal.to_array());
        let places: Vec<_> = corners.iter().map(|corner| signed(*corner)).collect();
        // The coordinates of a file go up, and those of the engine go down.
        let coordinates = mesh
            .vertices
            .iter()
            .flat_map(|corner| [corner.coordinates.x, 1.0 - corner.coordinates.y]);
        let mut lists = vec![
            CornerList {
                kind: "LayerElementNormal",
                values: ("Normals", normals.map(f64::from).collect()),
                places: None,
            },
            CornerList {
                kind: "LayerElementUV",
                values: ("UV", coordinates.map(f64::from).collect()),
                places: Some(("UVIndex", places.clone())),
            },
        ];
        if has_colours(export.scene.model.materials.get(mesh.material)) {
            let colours = mesh.vertices.iter().flat_map(|vertex| vertex.colour.to_array());
            lists.push(CornerList {
                kind: "LayerElementColor",
                values: ("Colors", colours.map(f64::from).collect()),
                places: Some(("ColorIndex", places)),
            });
        }
        self.add_lists(geometry, lists);
    }

    /// Adds what the corners have, and the material that all the faces have.
    fn add_lists(&mut self, geometry: NodeId, lists: Vec<CornerList>) {
        let mut kinds: Vec<_> = lists.iter().map(|list| list.kind).collect();
        for list in lists {
            let node = self.node(geometry, list.kind, [0.into()]);
            let reference = if list.places.is_some() {
                "IndexToDirect"
            } else {
                "Direct"
            };
            self.describe_list(node, ["ByPolygonVertex", reference]);
            let (name, values) = list.values;
            self.add(node, name, values);
            if let Some((name, places)) = list.places {
                self.add(node, name, places);
            }
        }
        let kind = "LayerElementMaterial";
        let node = self.node(geometry, kind, [0.into()]);
        self.describe_list(node, ["AllSame", "IndexToDirect"]);
        self.add(node, "Materials", vec![0_i32]);
        kinds.push(kind);
        let layer = self.node(geometry, "Layer", [0.into()]);
        self.add(layer, "Version", LAYER_VERSION);
        for kind in kinds {
            let element = self.node(layer, "LayerElement", []);
            self.add(element, "Type", kind);
            self.add(element, "TypedIndex", 0);
        }
    }

    /// Adds what the values of a list are for, and how they are found.
    fn describe_list(&mut self, list: NodeId, [mapping, reference]: [&str; 2]) {
        self.add(list, "Version", LIST_VERSION);
        self.add(list, "Name", "");
        self.add(list, "MappingInformationType", mapping);
        self.add(list, "ReferenceInformationType", reference);
    }

    /// Adds what makes the joints move the points of a surface.
    fn add_skin(&mut self, name: &str, geometry: i64, export: &SceneExport, welded: &WeldedSurface) {
        let skin = self.object(["Deformer", "Deformer"], name, "Skin");
        self.add(skin.node, "Version", SKIN_VERSION);
        self.connect(skin.number, geometry);
        for (joint, shares) in &welded.shares {
            let joint = usize::from(*joint);
            let bone = self.joints.get(joint).copied().flatten();
            let place = export.scene.model.skeleton.joints.get(joint);
            let (Some(bone), Some(place)) = (bone, place) else {
                continue;
            };
            let cluster = self.object(["Deformer", "SubDeformer"], name, "Cluster");
            let (points, weights): (Vec<i32>, Vec<f64>) = shares
                .iter()
                .map(|(point, share)| (signed(*point), f64::from(*share)))
                .unzip();
            self.add(cluster.node, "Version", CLUSTER_VERSION);
            self.node(cluster.node, "UserData", ["".into(), "".into()]);
            self.add(cluster.node, "Indexes", points);
            self.add(cluster.node, "Weights", weights);
            self.add_matrix(cluster.node, "Transform", place.inverse_bind);
            self.add_matrix(cluster.node, "TransformLink", bound(place));
            self.connect(cluster.number, skin.number);
            self.connect(bone, cluster.number);
        }
    }
}

/// The place of something in a list, as the file has it.
fn signed(place: u32) -> i32 {
    i32::try_from(place).unwrap_or(i32::MAX)
}
