use ufbx::{LightType, Node, Scene};

use super::bind_places::BindPlaces;
use super::node_holder::NodeHolder;
use super::node_place::{NodePlace, is_same_place};
use super::space::FbxSpaces;
use super::{FbxReader, numbers};
use crate::exchange::{ExchangeLight, ExchangeNode};

/// The nodes of a file, each one followed by all that hangs from it.
pub(super) struct FbxNodes {
    pub(super) nodes: Vec<ExchangeNode>,
    /// The spaces the nodes are described in.
    pub(super) spaces: FbxSpaces,
    /// Where the nodes that the file does not store at rest are until a movement moves them, with their numbers in the file.
    pub(super) posed: Vec<(u32, NodePlace)>,
    /// Position of each node of the file among them.
    positions: Vec<Option<usize>>,
}

impl FbxNodes {
    pub(super) fn new(scene: &Scene) -> Self {
        let mut nodes = Self {
            nodes: Vec::new(),
            spaces: FbxSpaces::new(scene),
            posed: Vec::new(),
            positions: vec![None; scene.nodes.len()],
        };
        let binds = BindPlaces::new(scene);
        let top = NodeHolder {
            position: None,
            rest: numbers::transform(&scene.root_node.node_to_world),
        };
        for node in &scene.root_node.children {
            nodes.add(node, &binds, top);
        }
        nodes
    }

    /// Position of a node of the file.
    pub(super) fn position(&self, node: &Node) -> Option<usize> {
        self.positions
            .get(node.element.typed_id as usize)
            .copied()
            .flatten()
    }

    fn add(&mut self, node: &Node, binds: &BindPlaces, holder: NodeHolder) {
        let stored = NodePlace::of(&node.local_transform);
        let mut rest = holder.rest * stored.matrix();
        let mut place = self.spaces.local(node, &stored);
        // What the file stores is exact when it is the place at rest.
        if let Some(bind) = binds.of(node).filter(|bind| !is_same_place(bind, &rest)) {
            self.posed.push((node.element.typed_id, place));
            rest = *bind;
            let own = NodePlace::of_matrix(&(holder.rest.inverse() * *bind));
            place = self.spaces.local(node, &own);
        }
        let mesh = node.mesh.as_ref();
        let position = self.nodes.len();
        self.nodes.push(ExchangeNode {
            name: named(&node.element.name),
            parent: holder.position,
            translation: place.translation,
            rotation: place.rotation,
            scale: place.scale,
            is_holder: node.light.is_some()
                || node.camera.is_some()
                || mesh.is_some_and(|mesh| !mesh.skin_deformers.is_empty()),
        });
        if let Some(own) = self.positions.get_mut(node.element.typed_id as usize) {
            *own = Some(position);
        }
        let held = NodeHolder {
            position: Some(position),
            rest,
        };
        for child in &node.children {
            self.add(child, binds, held);
        }
    }
}

/// A name of the file, if it says anything.
pub(super) fn named(name: &str) -> Option<String> {
    (!name.is_empty()).then(|| name.to_owned())
}

impl FbxReader {
    /// The lights that shine from infinitely far away.
    pub(super) fn lights(&self) -> Vec<ExchangeLight> {
        let lights = self.scene.nodes.into_iter().filter_map(|node| {
            let light = node.light.as_ref()?;
            let node = self.nodes.position(node)?;
            (light.type_ == LightType::Directional).then(|| ExchangeLight {
                node,
                direction: numbers::vector(light.local_direction),
                colour: numbers::vector(light.color),
                intensity: light.intensity as f32,
            })
        });
        lights.collect()
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use crate::exchange::ExchangeScene;
    use crate::source::SourceFile;

    /// Two bones of one metre that the file stores in a pose, the second one being bent to the side.
    ///
    /// `rests` are the places of the bones at rest from the world, along Y.
    fn text(rests: [f32; 2]) -> String {
        let bone = |number: u32, turn: f32| {
            format!(
                r#"    Model: {number}, "Model::bone{number}", "LimbNode" {{
        Version: 232
        Properties70: {{
            P: "Lcl Translation", "Lcl Translation", "", "A",0,1,0
            P: "Lcl Rotation", "Lcl Rotation", "", "A",0,0,{turn}
        }}
    }}
    NodeAttribute: {number}0, "NodeAttribute::", "LimbNode" {{
        TypeFlags: "Skeleton"
    }}
"#
            )
        };
        let rest = |number: u32, height: f32| {
            format!(
                r#"        PoseNode: {{
            Node: {number}
            Matrix: *16 {{
                a: 1,0,0,0,0,1,0,0,0,0,1,0,0,{height},0,1
            }}
        }}
"#
            )
        };
        let bones = [bone(2, 0.0), bone(3, 90.0)].concat();
        let rests = [rest(2, rests[0]), rest(3, rests[1])].concat();
        format!(
            r#"; FBX 7.4.0 project file
FBXHeaderExtension: {{
    FBXHeaderVersion: 1003
    FBXVersion: 7400
}}
GlobalSettings: {{
    Version: 1000
    Properties70: {{
        P: "UnitScaleFactor", "double", "Number", "",100
    }}
}}
Objects: {{
{bones}    Pose: 5, "Pose::rest", "BindPose" {{
        Type: "BindPose"
        Version: 100
        NbPoseNodes: 2
{rests}    }}
    AnimationStack: 6, "AnimStack::wave", "" {{
    }}
    AnimationLayer: 7, "AnimLayer::wave", "" {{
    }}
}}
Connections: {{
    C: "OO",2,0
    C: "OO",3,2
    C: "OO",20,2
    C: "OO",30,3
    C: "OO",7,6
}}
"#
        )
    }

    fn read(rests: [f32; 2]) -> ExchangeScene {
        let text = text(rests);
        let scene = ExchangeScene::read(&SourceFile::alone(text.as_bytes()));
        scene.expect("a valid file").expect("a scene")
    }

    #[test]
    fn the_nodes_are_where_the_surfaces_were_tied_to_them() {
        let scene = read([1.0, 3.0]);
        let places = scene.nodes.iter().map(|node| node.translation);
        assert!(
            places
                .zip([1.0, 2.0])
                .all(|(place, height)| place.abs_diff_eq(Vec3::Y * height, 1e-4)),
            "{:?}",
            scene.nodes
        );
        assert!(scene.nodes[1].rotation.is_near_identity(), "{:?}", scene.nodes[1]);
        // The second bone alone is not at rest, which the movement still shows.
        let moved = scene.movements[0].channels.iter().map(|channel| channel.node);
        assert_eq!(moved.collect::<Vec<_>>(), [1; 3]);
    }
}
