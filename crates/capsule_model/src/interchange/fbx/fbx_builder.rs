use std::collections::BTreeMap;

use fbxcel::low::v7400::AttributeValue;
use fbxcel::tree::v7400::{NodeId, Tree};

use super::{FbxObject, PropertyValue, binary_file};
use crate::interchange::ExportError;

/// Version of the counts of the objects.
const DEFINITIONS_VERSION: i32 = 100;
/// Number of the first object, the smaller ones being those of the format.
const FIRST_NUMBER: i64 = 1000;
/// Number of what holds everything that is at the top.
pub(super) const SCENE: i64 = 0;

/// An FBX file that is being made.
#[derive(Debug)]
pub(in crate::interchange) struct FbxBuilder {
    pub(super) tree: Tree,
    /// Number of the node of each joint of the scene, when it is written.
    pub(super) joints: Vec<Option<i64>>,
    /// Numbers of the materials of the scene.
    pub(super) materials: Vec<i64>,
    definitions: NodeId,
    objects: NodeId,
    connections: NodeId,
    /// How many objects of each kind there are.
    counts: BTreeMap<&'static str, i32>,
    last: i64,
}

impl FbxBuilder {
    /// A file without any object, whose last movement ends at a moment in seconds.
    pub(in crate::interchange) fn new(length: f32) -> Self {
        let mut tree = Tree::default();
        let root = tree.root().node_id();
        let nodes = ["Definitions", "Objects", "Connections"].map(|name| tree.create_node(name));
        let [definitions, objects, connections] = nodes;
        let mut builder = Self {
            tree,
            joints: Vec::new(),
            materials: Vec::new(),
            definitions,
            objects,
            connections,
            counts: BTreeMap::from([("GlobalSettings", 1)]),
            last: FIRST_NUMBER,
        };
        builder.add_header(root, length);
        for node in nodes {
            builder.tree.append(node, root);
        }
        let takes = builder.node(root, "Takes", []);
        builder.add(takes, "Current", "");
        builder
    }

    /// Adds a node with its attributes under another one.
    pub(super) fn node(
        &mut self,
        parent: NodeId,
        name: &str,
        attributes: impl IntoIterator<Item = AttributeValue>,
    ) -> NodeId {
        let node = self.tree.append_new(parent, name);
        for attribute in attributes {
            self.tree.append_attribute(node, attribute);
        }
        node
    }

    /// Adds a value under a node.
    pub(super) fn add(&mut self, parent: NodeId, name: &str, value: impl Into<AttributeValue>) {
        self.node(parent, name, [value.into()]);
    }

    /// Adds properties to a node.
    pub(super) fn properties<'a>(
        &mut self,
        parent: NodeId,
        properties: impl IntoIterator<Item = (&'a str, PropertyValue<'a>)>,
    ) {
        let list = self.node(parent, "Properties70", []);
        for (name, value) in properties {
            self.node(list, "P", value.attributes(name));
        }
    }

    /// Gives a number to something.
    pub(super) const fn number(&mut self) -> i64 {
        self.last += 1;
        self.last
    }

    /// Adds an object of a kind and of a class, whose names are not always the same, with a name and what it is.
    pub(super) fn object(&mut self, [kind, class]: [&'static str; 2], name: &str, role: &str) -> FbxObject {
        let number = self.number();
        let name = FbxObject::full_name(name, class);
        let node = self.node(self.objects, kind, [number.into(), name.into(), role.into()]);
        *self.counts.entry(kind).or_default() += 1;
        FbxObject { number, node }
    }

    /// Makes an object part of another one.
    pub(super) fn connect(&mut self, child: i64, parent: i64) {
        self.node(self.connections, "C", ["OO".into(), child.into(), parent.into()]);
    }

    /// Makes an object give the value of a property of another one.
    pub(super) fn connect_property(&mut self, child: i64, parent: i64, property: &str) {
        self.node(
            self.connections,
            "C",
            ["OP".into(), child.into(), parent.into(), property.into()],
        );
    }

    /// The file.
    pub(in crate::interchange) fn finish(mut self) -> Result<Vec<u8>, ExportError> {
        let definitions = self.definitions;
        self.add(definitions, "Version", DEFINITIONS_VERSION);
        self.add(definitions, "Count", self.counts.values().sum::<i32>());
        for (kind, count) in std::mem::take(&mut self.counts) {
            let definition = self.node(definitions, "ObjectType", [kind.into()]);
            self.add(definition, "Count", count);
        }
        Ok(binary_file(&self.tree)?)
    }
}
