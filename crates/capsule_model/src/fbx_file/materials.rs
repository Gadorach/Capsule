use glam::{Affine2, Vec2, Vec3, Vec3Swizzles, Vec4Swizzles};
use ufbx::{Material, MaterialMap, ShaderType, Texture, WrapMode, find_prop};

use super::nodes::named;
use super::{FbxReader, numbers};
use crate::exchange::{
    ExchangeLayer, ExchangeMaterial, ExchangePicture, PictureContent, Transparency, displayed,
};
use crate::texture::TextureWrap;

/// Property of the materials that say their opacity.
const OPACITY: &str = "Opacity";
/// What parts the folders of a path, whichever system wrote it.
const SEPARATORS: [char; 2] = ['/', '\\'];

impl FbxReader {
    /// The materials and the pictures they show.
    pub(super) fn materials(&self) -> (Vec<ExchangeMaterial>, Vec<ExchangePicture>) {
        let pictures = self.scene.textures.into_iter().map(picture);
        let materials = self.scene.materials.into_iter().map(material);
        (materials.collect(), pictures.collect())
    }
}

/// The picture that gives its colour to a material.
pub(super) fn texture_of(material: &Material) -> Option<&Texture> {
    shown(&material.pbr.base_color)
}

/// The picture that gives a value, the first one when there are several.
fn shown(map: &MaterialMap) -> Option<&Texture> {
    let texture = map.texture.as_ref().filter(|_| map.texture_enabled)?;
    texture.file_textures.into_iter().next()
}

fn material(source: &Material) -> ExchangeMaterial {
    let surface = &source.pbr;
    let usual = ExchangeMaterial::default();
    let number = |map: &MaterialMap, usual: f32| {
        if map.has_value {
            map.value_vec4.x as f32
        } else {
            usual
        }
    };
    let texture = texture_of(source);
    // A picture takes the place of the value it gives.
    let colour = match texture {
        None if surface.base_color.has_value => numbers::colour(surface.base_color.value_vec4).xyz(),
        _ => Vec3::ONE,
    };
    let opacity = Opacity::of(source, usual.alpha);
    ExchangeMaterial {
        name: named(&source.element.name),
        colour: displayed(colour * number(&surface.base_factor, 1.0)),
        alpha: opacity.amount,
        roughness: number(&surface.roughness, usual.roughness),
        transparency: if opacity.has_picture || opacity.amount < usual.alpha {
            Transparency::Mixed
        } else {
            Transparency::Opaque
        },
        is_two_sided: source.features.double_sided.enabled,
        is_lit: !source.features.unlit.enabled,
        layer: texture.map(layer),
    }
}

/// How much of what is behind a material it hides.
struct Opacity {
    amount: f32,
    /// Whether a picture gives it too.
    has_picture: bool,
}

impl Opacity {
    fn of(source: &Material, usual: f32) -> Self {
        let is_plain = matches!(source.shader_type, ShaderType::FbxLambert | ShaderType::FbxPhong);
        let maps = if is_plain {
            // These materials say how much is seen through them.
            [&source.fbx.transparency_factor, &source.fbx.transparency_color]
        } else {
            [&source.pbr.opacity; 2]
        };
        let has_picture = maps.iter().any(|map| shown(map).is_some());
        let value = |map: &MaterialMap| map.has_value.then_some(map.value_vec4.x as f32);
        let own = if is_plain {
            find_prop(&source.element.props, OPACITY).map(|own| own.value_vec4.x as f32)
        } else {
            value(&source.pbr.opacity).filter(|_| !has_picture)
        };
        // The programs that do not say the opacity multiply the colour of what is seen by its amount.
        let seen_through = maps.into_iter().filter(|_| is_plain && !has_picture);
        let seen_through = seen_through
            .filter_map(value)
            .reduce(|amount, colour| amount * colour);
        Self {
            amount: own.unwrap_or_else(|| usual - seen_through.unwrap_or_default()),
            has_picture,
        }
    }
}

fn layer(texture: &Texture) -> ExchangeLayer {
    // The coordinates of a file go up, and those of the engine go down.
    let turned = Affine2::from_scale_angle_translation(Vec2::new(1.0, -1.0), 0.0, Vec2::Y);
    let placement = numbers::transform(&texture.uv_to_texture);
    let placement = Affine2::from_cols(
        placement.matrix3.x_axis.xy(),
        placement.matrix3.y_axis.xy(),
        placement.translation.xy(),
    );
    ExchangeLayer {
        picture: texture.element.typed_id as usize,
        wrap: [texture.wrap_u, texture.wrap_v].map(|wrap| match wrap {
            WrapMode::Repeat => TextureWrap::Repeat,
            WrapMode::Clamp => TextureWrap::Clamp,
        }),
        placement: turned * placement * turned,
    }
}

/// A picture, which is beside the file, under its path or its name alone, when it is not in the file.
fn picture(texture: &Texture) -> ExchangePicture {
    let paths = [&texture.relative_filename, &texture.filename].map(|path| path.replace(SEPARATORS, "/"));
    let path = paths.into_iter().find(|path| !path.is_empty());
    let mut names: Vec<_> = path.into_iter().collect();
    if let Some((_, name)) = names.first().and_then(|path| path.rsplit_once('/')) {
        names.push(name.to_owned());
    }
    let name = names.last().cloned();
    ExchangePicture {
        name: name.unwrap_or_else(|| texture.element.name.to_string()),
        content: if texture.content.is_empty() {
            PictureContent::Beside(names)
        } else {
            PictureContent::Inside(texture.content.to_vec())
        },
    }
}
