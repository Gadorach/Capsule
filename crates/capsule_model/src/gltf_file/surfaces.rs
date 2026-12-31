use glam::{Affine3A, Mat4, Vec2, Vec3, Vec4};
use gltf::mesh::Mode;
use gltf::{Node, Primitive, Semantic};

use super::GltfReader;
use super::materials::coordinate_set;
use crate::DecodeError;
use crate::exchange::{ExchangeCorner, ExchangeSurface, SurfaceBinding, displayed};

impl GltfReader {
    pub(super) fn surfaces(&self) -> Result<Vec<ExchangeSurface>, DecodeError> {
        let mut surfaces = Vec::new();
        for node in self.document.nodes() {
            let (Some(position), Some(mesh)) = (self.nodes.position(&node), node.mesh()) else {
                continue;
            };
            let bindings = self.bindings(&node, position);
            let name = node.name().or_else(|| mesh.name()).map(str::to_owned);
            for primitive in mesh.primitives() {
                let surface = self.surface(&primitive, &bindings)?;
                surfaces.extend(surface.map(|surface| ExchangeSurface {
                    name: name.clone(),
                    ..surface
                }));
            }
        }
        Ok(surfaces)
    }

    fn bindings(&self, node: &Node, position: usize) -> Vec<SurfaceBinding> {
        let Some(skin) = node.skin() else {
            return vec![SurfaceBinding {
                node: position,
                placement: Affine3A::IDENTITY,
            }];
        };
        let reader = skin.reader(|buffer| self.buffer(&buffer));
        let mut inverses = reader.read_inverse_bind_matrices();
        let bindings = skin.joints().map(|joint| {
            let inverse = inverses.as_mut().and_then(Iterator::next);
            SurfaceBinding {
                node: self.nodes.position(&joint).unwrap_or(position),
                placement: inverse.map_or(Affine3A::IDENTITY, |inverse| {
                    Affine3A::from_mat4(Mat4::from_cols_array_2d(&inverse))
                }),
            }
        });
        bindings.collect()
    }

    /// The triangles of a primitive, or nothing when it has points or lines.
    fn surface(
        &self,
        primitive: &Primitive,
        bindings: &[SurfaceBinding],
    ) -> Result<Option<ExchangeSurface>, DecodeError> {
        let reader = primitive.reader(|buffer| self.buffer(&buffer));
        let Some(positions) = reader.read_positions() else {
            return Ok(None);
        };
        let positions: Vec<_> = positions.map(Vec3::from).collect();
        let order: Vec<u32> = match reader.read_indices() {
            Some(indices) => indices.into_u32().collect(),
            None => (0..).take(positions.len()).collect(),
        };
        let Some(indices) = triangles(primitive.mode(), order) else {
            return Ok(None);
        };
        if indices.iter().any(|&index| index as usize >= positions.len()) {
            return Err(DecodeError::MissingCorner);
        }
        let normals: Vec<_> = reader.read_normals().into_iter().flatten().collect();
        let coordinates = reader.read_tex_coords(coordinate_set(&primitive.material()));
        let coordinates: Vec<_> = (coordinates.into_iter())
            .flat_map(|coordinates| coordinates.into_f32())
            .collect();
        let colours: Vec<_> = (reader.read_colors(0).into_iter())
            .flat_map(|colours| colours.into_rgba_f32())
            .collect();
        let joints: Vec<_> = (reader.read_joints(0).into_iter())
            .flat_map(|joints| joints.into_u16())
            .collect();
        let weights: Vec<_> = (reader.read_weights(0).into_iter())
            .flat_map(|weights| weights.into_f32())
            .collect();
        let corners = positions.iter().enumerate().map(|(index, &position)| {
            let colour = colours.get(index);
            ExchangeCorner {
                position,
                normal: normals.get(index).copied().map(Vec3::from),
                coordinates: coordinates.get(index).copied().map_or(Vec2::ZERO, Vec2::from),
                colour: colour.map_or(Vec4::ONE, |&[red, green, blue, alpha]| {
                    displayed(Vec3::new(red, green, blue)).extend(alpha)
                }),
                bindings: joints.get(index).copied().unwrap_or_default(),
                weights: weights
                    .get(index)
                    .copied()
                    .unwrap_or(ExchangeCorner::WHOLE_WEIGHT),
            }
        });
        Ok(Some(ExchangeSurface {
            name: None,
            material: primitive.material().index(),
            corners: corners.collect(),
            indices,
            bindings: bindings.to_owned(),
            is_coloured: primitive.get(&Semantic::Colors(0)).is_some(),
        }))
    }
}

/// The triangles made of corners in some order, or nothing when they are points or lines.
fn triangles(mode: Mode, order: Vec<u32>) -> Option<Vec<u32>> {
    match mode {
        Mode::Triangles => Some(order),
        Mode::TriangleStrip => {
            let triangles = order.array_windows().enumerate();
            let triangles = triangles.flat_map(|(index, &[first, second, third])| {
                // Every other triangle of a strip turns the other way.
                if index % 2 == 0 {
                    [first, second, third]
                } else {
                    [second, first, third]
                }
            });
            Some(triangles.collect())
        }
        Mode::TriangleFan => {
            let (&centre, edge) = order.split_first()?;
            let triangles = edge
                .array_windows()
                .flat_map(|&[second, third]| [centre, second, third]);
            Some(triangles.collect())
        }
        Mode::Points | Mode::Lines | Mode::LineLoop | Mode::LineStrip => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collision::CollisionMesh;
    use crate::model::Model;
    use crate::source::{Decode, NeighbourError, Neighbours, SourceFile};

    const HEADER_SIZE: usize = 12;
    const JSON_CHUNK: &[u8; 4] = b"JSON";
    const BINARY_CHUNK: &[u8; 4] = b"BIN\0";

    /// The data of a file, under the name `data name.bin`.
    #[derive(Debug)]
    struct Beside(Vec<u8>);

    impl Neighbours for Beside {
        fn read(&self, name: &str) -> Result<Vec<u8>, NeighbourError> {
            if name == "data name.bin" {
                Ok(self.0.clone())
            } else {
                Err("no such file".into())
            }
        }
    }

    /// Corners of one triangle that lies flat.
    fn corners() -> Vec<u8> {
        let corners: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [0.0, 0.0, 10.0], [10.0, 0.0, 0.0]];
        let numbers = corners.as_flattened().iter();
        numbers.flat_map(|number| number.to_le_bytes()).collect()
    }

    /// A triangle held by a node one unit above the root, `buffer` being what tells where its corners are.
    fn text(buffer: &str) -> String {
        format!(
            r#"{{
            "asset": {{ "version": "2.0" }},
            "scene": 0,
            "scenes": [{{ "nodes": [0] }}],
            "nodes": [
                {{ "name": "root", "children": [1] }},
                {{ "name": "floor", "mesh": 0, "translation": [0, 1, 0] }}
            ],
            "meshes": [{{ "primitives": [{{ "attributes": {{ "POSITION": 0 }}, "material": 0 }}] }}],
            "materials": [{{ "pbrMetallicRoughness": {{ "baseColorFactor": [1, 0, 0, 1] }} }}],
            "accessors": [{{
                "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                "min": [0, 0, 0], "max": [10, 0, 10]
            }}],
            "bufferViews": [{{ "buffer": 0, "byteLength": 36 }}],
            "buffers": [{{ "byteLength": 36 {buffer} }}]
        }}"#
        )
    }

    /// The same in one piece.
    fn file() -> Vec<u8> {
        let mut json = text("").into_bytes();
        json.resize(json.len().next_multiple_of(4), b' ');
        let mut chunks = Vec::new();
        for (kind, content) in [(JSON_CHUNK, json), (BINARY_CHUNK, corners())] {
            chunks.extend((content.len() as u32).to_le_bytes());
            chunks.extend(kind);
            chunks.extend(content);
        }
        let mut file = b"glTF".to_vec();
        file.extend(2_u32.to_le_bytes());
        file.extend(((HEADER_SIZE + chunks.len()) as u32).to_le_bytes());
        file.extend(chunks);
        file
    }

    #[test]
    fn a_file_becomes_a_model() {
        let model = Model::decode(&SourceFile::alone(&file())).expect("a valid file");
        assert_eq!((model.skeleton.joints.len(), model.part_count), (2, 1));
        let mesh = &model.meshes[0];
        assert_eq!(mesh.vertices[2].position, Vec3::new(10.0, 1.0, 0.0));
        assert_eq!(mesh.vertices[2].joints[0], 1);
        assert_eq!(mesh.vertices[0].normal, Vec3::Y);
        assert_eq!(mesh.indices, [0, 2, 1]);
        assert!(model.materials[mesh.material].diffuse.abs_diff_eq(Vec3::X, 1e-6));
    }

    #[test]
    fn a_file_in_text_is_the_same_with_its_data_beside_it_or_inside() {
        let whole = Model::decode(&SourceFile::alone(&file())).expect("a valid file");
        let beside = Beside(corners());
        let text = |buffer: &str| format!("\u{feff}\n{}", text(buffer));
        let content = text(r#", "uri": "data%20name.bin""#);
        let source = SourceFile {
            content: content.as_bytes(),
            neighbours: &beside,
            edits: &[],
        };
        assert_eq!(Model::decode(&source).expect("a valid file"), whole);
        let inside = text(
            r#", "uri": "data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAAAAAAAAAAAAACBBAAAgQQAAAAAAAAAA""#,
        );
        let source = SourceFile::alone(inside.as_bytes());
        assert_eq!(Model::decode(&source).expect("a valid file"), whole);
    }

    #[test]
    fn a_file_whose_data_is_missing_names_it() {
        let text = text(r#", "uri": "other.bin""#);
        let error = Model::decode(&SourceFile::alone(text.as_bytes())).expect_err("no data");
        assert_eq!(error.to_string(), "cannot read `other.bin`, which the file names");
    }

    #[test]
    fn a_file_becomes_a_floor() {
        let floor = CollisionMesh::decode(&SourceFile::alone(&file())).expect("a valid file");
        assert_eq!(floor.triangles[0].normal, Vec3::Y);
        assert_eq!(floor.heights_at(2.0, 2.0).collect::<Vec<_>>(), [1.0]);
    }

    #[test]
    fn a_damaged_file_is_refused() {
        assert!(Model::decode(&SourceFile::alone(&file()[..40])).is_err());
    }

    #[test]
    fn what_cannot_be_read_is_told() {
        let whole = text(r#", "uri": "data name.bin""#);
        let told = |right: &str, wrong: &str| {
            assert!(whole.contains(right), "{right}");
            let text = whole.replacen(right, wrong, 1);
            let source = SourceFile {
                content: text.as_bytes(),
                neighbours: &Beside(corners()),
                edits: &[],
            };
            Model::decode(&source).map_err(|error| error.to_string())
        };
        assert!(told("root", "root").is_ok());
        for (right, wrong, error) in [
            ("5126", "5123", "the accessor 0"),
            ("VEC3", "VEC2", "the accessor 0"),
            ("\"POSITION\": 0", "\"POSITION\": 9", "the accessor 9"),
            ("\"count\": 3", "\"count\": 4", "the accessor 0"),
            ("\"count\": 3", "\"count\": 0", "the accessor 0"),
            ("\"byteLength\": 36 }],", "\"byteLength\": 37 }],", "the view 0"),
        ] {
            let told = told(right, wrong).expect_err(wrong);
            assert!(told.contains(error), "{told}");
        }
        // A node cannot hang from itself.
        assert!(told("\"mesh\": 0", "\"mesh\": 0, \"children\": [0]").is_ok());
    }

    #[test]
    fn strips_and_fans_become_triangles() {
        let strip = triangles(Mode::TriangleStrip, vec![0, 1, 2, 3]);
        assert_eq!(strip, Some(vec![0, 1, 2, 2, 1, 3]));
        let fan = triangles(Mode::TriangleFan, vec![0, 1, 2, 3]);
        assert_eq!(fan, Some(vec![0, 1, 2, 0, 2, 3]));
        assert_eq!(triangles(Mode::Lines, vec![0, 1]), None);
    }
}
