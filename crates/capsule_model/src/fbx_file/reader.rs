use ufbx::{
    FileFormat, GeometryTransformHandling, InheritModeHandling, LoadOpts, MirrorAxis, SceneRoot,
    axes_right_handed_y_up,
};

use super::nodes::FbxNodes;
use crate::DecodeError;
use crate::exchange::ExchangeScene;
use crate::source::SourceFile;

/// A metre is as long as a unit of the game.
const UNIT_IN_METRES: f64 = 1.0;

/// An FBX file.
pub(crate) struct FbxReader {
    pub(super) scene: SceneRoot,
    pub(super) nodes: FbxNodes,
}

impl FbxReader {
    /// First bytes of a binary file.
    const MAGIC: &'static [u8] = b"Kaydara FBX Binary";
    /// Starts of a file in text.
    const TEXT_STARTS: [&'static [u8]; 2] = [b"; FBX", b"FBXHeaderExtension"];

    /// Whether a file is an FBX one.
    pub(crate) fn recognises(content: &[u8]) -> bool {
        let text = content.trim_ascii_start();
        content.starts_with(Self::MAGIC) || Self::TEXT_STARTS.iter().any(|start| text.starts_with(start))
    }

    /// Reads a file.
    pub(crate) fn new(file: &SourceFile<'_>) -> Result<Self, DecodeError> {
        let options = LoadOpts {
            file_format: FileFormat::Fbx,
            target_axes: axes_right_handed_y_up(),
            target_unit_meters: UNIT_IN_METRES,
            target_light_axes: axes_right_handed_y_up(),
            handedness_conversion_axis: MirrorAxis::X,
            geometry_transform_handling: GeometryTransformHandling::ModifyGeometry,
            inherit_mode_handling: InheritModeHandling::Compensate,
            use_blender_pbr_material: true,
            clean_skin_weights: true,
            generate_missing_normals: true,
            ..LoadOpts::default()
        };
        let scene = ufbx::load_memory(file.content, options).map_err(damaged)?;
        Ok(Self {
            nodes: FbxNodes::new(&scene),
            scene,
        })
    }

    /// What the file holds.
    pub(crate) fn scene(self) -> Result<ExchangeScene, DecodeError> {
        let (materials, pictures) = self.materials();
        Ok(ExchangeScene {
            surfaces: self.surfaces(),
            materials,
            pictures,
            lights: self.lights(),
            movements: self.movements()?,
            nodes: self.nodes.nodes,
        })
    }
}

/// The error of the library as one of the engine.
pub(super) fn damaged(error: ufbx::Error) -> DecodeError {
    let details = error.info();
    let mut reason = error.description.to_string();
    if !details.is_empty() {
        reason = format!("{reason}: {details}");
    }
    DecodeError::Fbx { reason }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use glam::{Vec2, Vec3};
    use image::{ImageFormat, RgbImage};

    use super::*;
    use crate::collision::CollisionMesh;
    use crate::model::Model;
    use crate::source::{Decode, NeighbourError, Neighbours};

    /// A white picture, under this name and no other.
    #[derive(Debug)]
    struct Picture(&'static str);

    impl Neighbours for Picture {
        fn read(&self, name: &str) -> Result<Vec<u8>, NeighbourError> {
            if name != self.0 {
                return Err("no such file".into());
            }
            let mut content = Cursor::new(Vec::new());
            RgbImage::from_pixel(1, 1, [u8::MAX; 3].into()).write_to(&mut content, ImageFormat::Png)?;
            Ok(content.into_inner())
        }
    }

    /// A square of ten metres that lies flat, a metre high, in a file in text.
    ///
    /// `up` is the number of the axis that goes up, and `metre` the length of a metre in the file.
    fn text(up: u8, metre: f32) -> String {
        let front = if up == 2 { 1 } else { 2 };
        let front_sign = if up == 2 { -1 } else { 1 };
        let place = |[x, y, z]: [f32; 3]| {
            let [x, y, z] = [x, y, z].map(|length| length * metre);
            if up == 2 {
                format!("{x},{},{y}", -z)
            } else {
                format!("{x},{y},{z}")
            }
        };
        let corners = [
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 10.0],
            [10.0, 0.0, 10.0],
            [10.0, 0.0, 0.0],
        ];
        let corners = corners.map(place).join(",");
        let height = place([0.0, 1.0, 0.0]);
        let unit = 100.0 / metre;
        format!(
            r#"; FBX 7.4.0 project file
FBXHeaderExtension: {{
    FBXHeaderVersion: 1003
    FBXVersion: 7400
}}
GlobalSettings: {{
    Version: 1000
    Properties70: {{
        P: "UpAxis", "int", "Integer", "",{up}
        P: "UpAxisSign", "int", "Integer", "",1
        P: "FrontAxis", "int", "Integer", "",{front}
        P: "FrontAxisSign", "int", "Integer", "",{front_sign}
        P: "CoordAxis", "int", "Integer", "",0
        P: "CoordAxisSign", "int", "Integer", "",1
        P: "UnitScaleFactor", "double", "Number", "",{unit}
    }}
}}
Objects: {{
    Geometry: 1, "Geometry::floor", "Mesh" {{
        Vertices: *12 {{
            a: {corners}
        }}
        PolygonVertexIndex: *4 {{
            a: 0,1,2,-4
        }}
        GeometryVersion: 124
        LayerElementUV: 0 {{
            Version: 101
            Name: "map1"
            MappingInformationType: "ByPolygonVertex"
            ReferenceInformationType: "Direct"
            UV: *8 {{
                a: 0,1,0,0,1,0,1,1
            }}
        }}
        Layer: 0 {{
            Version: 100
            LayerElement: {{
                Type: "LayerElementUV"
                TypedIndex: 0
            }}
        }}
    }}
    Model: 2, "Model::floor", "Mesh" {{
        Version: 232
        Properties70: {{
            P: "Lcl Translation", "Lcl Translation", "", "A",{height}
        }}
    }}
    Material: 3, "Material::oak", "" {{
        Version: 102
        ShadingModel: "lambert"
        Properties70: {{
            P: "DiffuseColor", "Color", "", "A",1,0,0
        }}
    }}
    Texture: 4, "Texture::wood", "" {{
        Type: "TextureVideoClip"
        RelativeFilename: "textures\wood.png"
    }}
}}
Connections: {{
    C: "OO",2,0
    C: "OO",1,2
    C: "OO",3,2
    C: "OP",4,3, "DiffuseColor"
}}
"#
        )
    }

    fn decode<T: Decode>(content: &str, picture: &'static str) -> Result<T, DecodeError> {
        T::decode(&SourceFile {
            content: content.as_bytes(),
            neighbours: &Picture(picture),
            edits: &[],
        })
    }

    #[test]
    fn the_axes_and_the_unit_of_a_file_become_those_of_the_game() {
        for (up, metre) in [(1, 1.0), (1, 100.0), (2, 1.0), (2, 100.0)] {
            let model: Model = decode(&text(up, metre), "textures/wood.png").expect("a valid file");
            let [joint] = model.skeleton.joints.as_slice() else {
                panic!("one joint");
            };
            assert!(
                joint.translation.abs_diff_eq(Vec3::Y, 1e-4),
                "{up} {metre}: {joint:?}"
            );
            assert!(
                joint.scale.abs_diff_eq(Vec3::ONE, 1e-4),
                "{up} {metre}: {joint:?}"
            );
            let mesh = &model.meshes[0];
            assert_eq!((mesh.vertices.len(), mesh.indices.len()), (4, 6));
            let far = mesh.vertices[2];
            assert!(
                far.position.abs_diff_eq(Vec3::new(10.0, 1.0, 10.0), 1e-3),
                "{far:?}"
            );
            assert!(far.normal.abs_diff_eq(Vec3::Y, 1e-4), "{far:?}");
            assert_eq!(far.coordinates, Vec2::ONE);
            // The picture takes the place of the colour.
            let material = &model.materials[mesh.material];
            assert!(material.diffuse.abs_diff_eq(Vec3::ONE, 1e-4), "{material:?}");
            assert_eq!(material.layers.len(), 1);
            assert_eq!(model.textures[0].pixels, [u8::MAX; 4]);
        }
    }

    #[test]
    fn a_file_becomes_a_floor() {
        // Nothing is seen of a floor, whose picture can be missing.
        let floor: CollisionMesh = decode(&text(1, 100.0), "").expect("a valid file");
        assert!(floor.triangles[0].normal.abs_diff_eq(Vec3::Y, 1e-4));
        let height = floor.heights_at(2.0, 3.0).next().expect("a floor");
        assert!((height - 1.0).abs() < 1e-4, "{height}");
    }

    #[test]
    fn a_picture_is_found_beside_the_file_too_and_named_when_it_is_missing() {
        assert!(decode::<Model>(&text(1, 1.0), "wood.png").is_ok());
        let error = decode::<Model>(&text(1, 1.0), "oak.png").expect_err("no picture");
        assert_eq!(
            error.to_string(),
            "cannot read `textures/wood.png`, which the file names"
        );
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let text = text(1, 1.0);
        let error = decode::<Model>(&text[..text.len() / 2], "wood.png").expect_err("half a file");
        assert!(matches!(error, DecodeError::Fbx { .. }), "{error}");
        let binary = SourceFile::alone(FbxReader::MAGIC);
        assert!(Model::decode(&binary).is_err());
    }
}
