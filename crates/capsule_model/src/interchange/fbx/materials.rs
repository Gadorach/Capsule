use glam::{Affine2, Vec2, Vec3};

use super::{FbxBuilder, PropertyValue};
use crate::interchange::scene_export::name_of;
use crate::interchange::written::MaterialLook;
use crate::interchange::{ExportError, SceneExport};
use crate::material::TextureLayer;
use crate::texture::TextureWrap;

const MATERIAL_VERSION: i32 = 102;
const TEXTURE_VERSION: i32 = 202;
const MODEL: &str = "phong";
/// How sharp the highlights of the format are, for a surface that blurs nothing.
const SHARPEST: f64 = 10.0;
/// The opacity of an image comes from the image.
const OWN_OPACITY: i32 = 2;
const REPEATED: i32 = 0;
const CLAMPED: i32 = 1;
/// The properties of a material that an image can give.
const COLOUR: &str = "DiffuseColor";
const TRANSPARENCY: &str = "TransparencyFactor";

impl FbxBuilder {
    /// Adds the images, which are inside of the file, and the materials that show them.
    pub(in crate::interchange) fn add_materials(&mut self, export: &SceneExport) -> Result<(), ExportError> {
        let model = &export.scene.model;
        let mut images = Vec::new();
        for (position, texture) in model.textures.iter().enumerate() {
            let name = name_of(&export.names.textures, position);
            let name = name.unwrap_or_else(|| format!("image{position}"));
            let content = texture.to_png().map_err(|source| ExportError::Image {
                name: name.clone(),
                source,
            })?;
            let file = format!("{name}.png");
            let video = self.object(["Video", "Video"], &name, "Clip");
            self.add(video.node, "Type", "Clip");
            self.properties(video.node, [("Path", PropertyValue::Text(&file))]);
            self.add(video.node, "UseMipMap", 0);
            self.add(video.node, "Filename", file.as_str());
            self.add(video.node, "RelativeFilename", file.as_str());
            self.add(video.node, "Content", content);
            images.push((video.number, name, file));
        }
        for (position, material) in model.materials.iter().enumerate() {
            let name = name_of(&export.names.materials, position);
            let name = name.unwrap_or_else(|| format!("material{position}"));
            let look = MaterialLook::new(material);
            let own = self.object(["Material", "Material"], &name, "");
            self.add(own.node, "Version", MATERIAL_VERSION);
            self.add(own.node, "ShadingModel", MODEL);
            self.add(own.node, "MultiLayer", 0);
            self.properties(own.node, look_properties(&look));
            self.materials.push(own.number);
            let Some((layer, (video, name, file))) = look
                .layer
                .and_then(|layer| Some((layer, images.get(layer.texture)?)))
            else {
                continue;
            };
            let texture = self.object(["Texture", "Texture"], name, "");
            self.add(texture.node, "Type", "TextureVideoClip");
            self.add(texture.node, "Version", TEXTURE_VERSION);
            self.properties(texture.node, layer_properties(layer));
            self.add(texture.node, "FileName", file.as_str());
            self.add(texture.node, "RelativeFilename", file.as_str());
            self.connect(*video, texture.number);
            self.connect_property(texture.number, own.number, COLOUR);
            if look.is_mixed || look.holes.is_some() {
                self.connect_property(texture.number, own.number, TRANSPARENCY);
            }
        }
        Ok(())
    }
}

/// How a material looks, in the terms of the format.
fn look_properties(look: &MaterialLook) -> [(&'static str, PropertyValue<'static>); 8] {
    let transparency = 1.0 - look.alpha;
    let sharpness = ((1.0 - f64::from(look.roughness)) * SHARPEST).powi(2);
    [
        (COLOUR, PropertyValue::Colour(look.colour)),
        ("DiffuseFactor", PropertyValue::Number(1.0)),
        // The programs multiply the colour by the amount, or look at one of them only.
        (
            "TransparentColor",
            PropertyValue::Colour(if transparency > 0.0 { Vec3::ONE } else { Vec3::ZERO }),
        ),
        (TRANSPARENCY, PropertyValue::Number(transparency.into())),
        ("Opacity", PropertyValue::Number(look.alpha.into())),
        (
            "SpecularFactor",
            PropertyValue::Number(1.0 - f64::from(look.roughness)),
        ),
        ("Shininess", PropertyValue::Number(sharpness)),
        ("ShininessExponent", PropertyValue::Number(sharpness)),
    ]
}

/// How a layer shows its image, in the terms of the format.
fn layer_properties(layer: &TextureLayer) -> [(&'static str, PropertyValue<'static>); 6] {
    // The coordinates of a file go up, and those of the engine go down.
    let turned = Affine2::from_scale_angle_translation(Vec2::new(1.0, -1.0), 0.0, Vec2::Y);
    // The file says where the image is among the coordinates, which it turns before it resizes them.
    // An image that is both turned and stretched is not exactly at its place.
    let placement = (turned * layer.placement * turned).inverse();
    let (scale, angle, translation) = placement.to_scale_angle_translation();
    let [across, down] = layer.wrap.map(|wrap| {
        PropertyValue::Choice(match wrap {
            TextureWrap::Clamp => CLAMPED,
            // The format knows no mirror.
            TextureWrap::Mirror | TextureWrap::Repeat => REPEATED,
        })
    });
    [
        ("AlphaSource", PropertyValue::Choice(OWN_OPACITY)),
        ("WrapModeU", across),
        ("WrapModeV", down),
        ("Translation", PropertyValue::Vector(translation.extend(0.0))),
        ("Rotation", PropertyValue::Vector(Vec3::Z * angle.to_degrees())),
        ("Scaling", PropertyValue::Vector(scale.extend(1.0))),
    ]
}
