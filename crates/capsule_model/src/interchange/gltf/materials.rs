use glam::Affine2;
use gltf::json::extensions::material::{Material as MaterialExtensions, Unlit};
use gltf::json::extensions::texture::{
    Info as InfoExtensions, TextureTransform, TextureTransformOffset, TextureTransformRotation,
    TextureTransformScale,
};
use gltf::json::image::MimeType;
use gltf::json::material::{
    AlphaCutoff, AlphaMode, EmissiveFactor, PbrBaseColorFactor, PbrMetallicRoughness, StrengthFactor,
};
use gltf::json::texture::{Info, MagFilter, MinFilter, Sampler, WrappingMode};
use gltf::json::validation::Checked::Valid;
use gltf::json::{Extras, Image, Index, Material as GltfMaterial, Texture};

use super::GltfBuilder;
use super::nodes::index;
use crate::interchange::scene_export::name_of;
use crate::interchange::written::{MaterialLook, two_sided_materials};
use crate::interchange::{ExportError, SceneExport};
use crate::material::{Material, TextureLayer};
use crate::texture::TextureWrap;

const PICTURE_TYPE: &str = "image/png";
const UNLIT: &str = "KHR_materials_unlit";
const PLACEMENT: &str = "KHR_texture_transform";

impl GltfBuilder {
    /// Adds the images and the materials, in their order.
    pub(in crate::interchange) fn add_materials(&mut self, export: &SceneExport) -> Result<(), ExportError> {
        let model = &export.scene.model;
        for (position, texture) in model.textures.iter().enumerate() {
            let name = name_of(&export.names.textures, position);
            let content = texture.to_png().map_err(|source| ExportError::Image {
                name: name.clone().unwrap_or_else(|| position.to_string()),
                source,
            })?;
            let view = self.view(&content, None);
            self.root.push(Image {
                buffer_view: Some(view),
                mime_type: Some(MimeType(PICTURE_TYPE.to_owned())),
                name,
                uri: None,
                extensions: None,
                extras: Extras::default(),
            });
        }
        let sides = two_sided_materials(model);
        for (position, material) in model.materials.iter().enumerate() {
            let name = name_of(&export.names.materials, position);
            self.add_material(name, material, sides[position]);
        }
        Ok(())
    }

    fn add_material(&mut self, name: Option<String>, material: &Material, is_two_sided: bool) {
        let look = MaterialLook::new(material);
        let picture = look.layer.map(|layer| self.picture(layer));
        let (mode, limit) = match look.holes {
            _ if look.is_mixed => (AlphaMode::Blend, None),
            Some(limit) => (AlphaMode::Mask, Some(AlphaCutoff(limit))),
            None => (AlphaMode::Opaque, None),
        };
        if !material.is_lit {
            self.use_extension(UNLIT);
        }
        self.root.push(GltfMaterial {
            alpha_cutoff: limit,
            alpha_mode: Valid(mode),
            double_sided: is_two_sided,
            name,
            pbr_metallic_roughness: PbrMetallicRoughness {
                base_color_factor: PbrBaseColorFactor(look.colour.extend(look.alpha).to_array()),
                base_color_texture: picture,
                metallic_factor: StrengthFactor(0.0),
                roughness_factor: StrengthFactor(look.roughness),
                metallic_roughness_texture: None,
                extensions: None,
                extras: Extras::default(),
            },
            normal_texture: None,
            occlusion_texture: None,
            emissive_texture: None,
            emissive_factor: EmissiveFactor::default(),
            extensions: (!material.is_lit).then_some(MaterialExtensions {
                unlit: Some(Unlit {}),
            }),
            extras: Extras::default(),
        });
    }

    /// Adds how a layer shows its image.
    fn picture(&mut self, layer: &TextureLayer) -> Info {
        let [across, down] = layer.wrap.map(|wrap| {
            Valid(match wrap {
                TextureWrap::Clamp => WrappingMode::ClampToEdge,
                TextureWrap::Mirror => WrappingMode::MirroredRepeat,
                TextureWrap::Repeat => WrappingMode::Repeat,
            })
        });
        let sampler = self.root.push(Sampler {
            mag_filter: Some(Valid(MagFilter::Linear)),
            min_filter: Some(Valid(MinFilter::LinearMipmapLinear)),
            name: None,
            wrap_s: across,
            wrap_t: down,
            extensions: None,
            extras: Extras::default(),
        });
        let texture: Index<Texture> = self.root.push(Texture {
            name: None,
            sampler: Some(sampler),
            source: index(layer.texture),
            extensions: None,
            extras: Extras::default(),
        });
        let is_placed = layer.placement != Affine2::IDENTITY;
        if is_placed {
            self.use_extension(PLACEMENT);
        }
        Info {
            index: texture,
            tex_coord: 0,
            extensions: is_placed.then(|| InfoExtensions {
                texture_transform: Some(placement(&layer.placement)),
            }),
            extras: Extras::default(),
        }
    }
}

fn placement(placement: &Affine2) -> TextureTransform {
    let (scale, angle, offset) = placement.to_scale_angle_translation();
    TextureTransform {
        offset: TextureTransformOffset(offset.to_array()),
        // The coordinates go down, which makes the turns go the other way.
        rotation: TextureTransformRotation(-angle),
        scale: TextureTransformScale(scale.to_array()),
        tex_coord: None,
        extras: Extras::default(),
    }
}
