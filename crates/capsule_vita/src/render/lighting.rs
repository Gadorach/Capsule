//! Select the RGB multiplier baked into a batch for GL_MODULATE.
//! Opacity has its own source and is independent of the RGB operation.
use capsule_model::material::{
    ColourCombine, ColourSource, LayerTarget, Material, TextureCoordinates, TextureLayer,
};
use glam::Vec3;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Fighter,
    Scenery,
}

pub(super) struct Surface<'a> {
    pub layer: Option<&'a TextureLayer>,
    tint: Vec3,
    vertex: bool,
    lit: bool,
}

fn replaces_rgb(layer: &TextureLayer) -> bool {
    layer.colour == ColourCombine::Replace || (layer.colour == ColourCombine::Blend && layer.amount == 1.)
}

impl Kind {
    pub fn surface(self, mat: &Material) -> Surface<'_> {
        let mut layers = mat
            .layers
            .iter()
            .filter(|l| l.coordinates == TextureCoordinates::Surface);
        let first = layers.next();
        // On some bodies two diffuse layers paint the same mesh. The last
        // full blend takes over, including its own UV placement. Terrain
        // keeps its existing colour layer and separate alpha-mask path.
        let layer = if self == Self::Fighter {
            layers
                .rfind(|l| l.target != LayerTarget::Specular && replaces_rgb(l))
                .or(first)
        } else {
            first
        };
        let mut lit = mat.is_lit;
        let mut vertex = mat.colour_source != ColourSource::Material;
        let mut tint = if mat.colour_source == ColourSource::Vertex {
            Vec3::ONE
        } else {
            mat.diffuse
        };
        if let Some(l) = layer {
            if self == Self::Fighter && l.target != LayerTarget::Specular && replaces_rgb(l) {
                // Capsule's combined_colour mixes diffuse and texture *before*
                // lighting. At weight one the material tint has no share.
                // A final-layer replacement also supersedes the light.
                tint = Vec3::ONE;
                lit &= l.target != LayerTarget::Final;
                vertex &= lit;
            } else if l.colour == ColourCombine::Replace {
                tint = Vec3::ONE;
                vertex = false;
            }
        }
        Surface {
            layer,
            tint,
            vertex,
            lit,
        }
    }
}

impl Surface<'_> {
    pub fn multiplier(&self, colour: Vec3, normal_y: f32) -> Vec3 {
        let base = if self.vertex {
            self.tint * colour
        } else {
            self.tint
        };
        if self.lit {
            base * (0.78 + 0.22 * normal_y)
        } else {
            base
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use capsule_model::material::AlphaCombine;

    fn body() -> Material {
        let mut layer = TextureLayer::showing(0);
        layer.colour = ColourCombine::Blend;
        layer.alpha = AlphaCombine::Keep;
        Material {
            diffuse: Vec3::splat(0.7),
            layers: vec![layer],
            ..Default::default()
        }
    }

    #[test]
    fn a_full_diffuse_blend_keeps_light_but_drops_the_material_tint() {
        let mut mat = body();
        let vertex = Vec3::new(0.6, 0.9, 0.3);
        let rgb = |mat: &Material| Kind::Fighter.surface(mat).multiplier(vertex, 0.);
        assert_eq!(rgb(&mat), Vec3::splat(0.78));
        assert_eq!(
            Kind::Scenery.surface(&mat).multiplier(vertex, 0.),
            mat.diffuse * 0.78
        );
        mat.colour_source = ColourSource::Both;
        assert_eq!(rgb(&mat), vertex * 0.78);
        mat.layers[0].target = LayerTarget::Final;
        assert_eq!(rgb(&mat), Vec3::ONE);
        mat.layers[0].target = LayerTarget::Diffuse;
        mat.is_lit = false;
        assert_eq!(rgb(&mat), Vec3::ONE);
    }

    #[test]
    fn the_last_full_rgb_layer_wins_but_masks_and_multiplication_keep_their_input() {
        let mut mat = body();
        mat.layers[0].colour = ColourCombine::Multiply;
        let rgb = |mat: &Material| Kind::Fighter.surface(mat).multiplier(Vec3::ONE, 1.);
        assert_eq!(rgb(&mat), mat.diffuse);
        mat.layers.push(TextureLayer {
            texture: 3,
            ..body().layers.remove(0)
        });
        mat.layers.push(TextureLayer {
            texture: 4,
            colour: ColourCombine::Keep,
            ..TextureLayer::showing(4)
        });
        assert_eq!(Kind::Fighter.surface(&mat).layer.unwrap().texture, 3);
        assert_eq!(Kind::Scenery.surface(&mat).layer.unwrap().texture, 0);
        assert_eq!(rgb(&mat), Vec3::ONE);
        mat.layers[1].amount = 0.5;
        assert_eq!(Kind::Fighter.surface(&mat).layer.unwrap().texture, 0);
        mat.layers.clear();
        assert_eq!(rgb(&mat), mat.diffuse);
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn dark_knight_blades_draw_their_shell_then_the_additive_core() -> anyhow::Result<()> {
        use anyhow::Context as _;
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = crate::game::Game::load(
            crate::paths(disc.into(), "../../content"),
            std::path::Path::new(&cache),
        )?;
        let definition = game.index.borg(&"pl0205".parse()?)?;
        let model: super::super::Model = game
            .library
            .model(&definition.appearances[&definition.default_colour])?;
        let object = super::super::Object::fighter_data(&model, |i| i as u32 + 1);
        assert!(object.batches[..object.opaque].iter().all(|b| b.layer <= 0));
        for part in [11, 12] {
            let layers: Vec<_> = object.batches[object.opaque..]
                .iter()
                .filter(|b| b.part == part)
                .collect();
            assert_eq!(layers.iter().map(|b| b.layer).collect::<Vec<_>>(), [1, 2]);
            assert!(
                layers
                    .iter()
                    .all(|b| !model.materials[model.meshes[b.mesh].material].writes_depth)
            );
            assert!(layers[1].vertices.iter().all(|v| v.colour[..3] == [255; 3]));
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn normal_knight_shield_keeps_its_textured_back_under_the_depth_mask() -> anyhow::Result<()> {
        use super::super::{DEPTH_ONLY, Object};
        use anyhow::Context as _;
        use capsule_model::material::BlendMode;
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = crate::game::Game::load(
            crate::paths(disc.into(), "../../content"),
            std::path::Path::new(&cache),
        )?;
        let definition = game.index.borg(&"pl020a".parse()?)?;
        let shield = definition
            .parts
            .values()
            .find(|p| p.guard.is_some())
            .context("shield")?
            .part;
        let model =
            crate::game::fighter_model(&game.library, &definition.appearances[&definition.default_colour])?;
        let object = Object::fighter_data(&model, |i| i as u32 + 1);
        let layers: Vec<_> = object.batches[..object.opaque]
            .iter()
            .filter(|b| b.part == shield)
            .collect();
        let mask = layers.last().context("shield mask")?;
        let mat = &model.materials[model.meshes[mask.mesh].material];
        assert_eq!(mat.blend, BlendMode::Unseen);
        assert!(mat.writes_depth && mat.diffuse == Vec3::Y);
        assert_eq!(mask.layer, DEPTH_ONLY);
        assert!(layers.iter().any(|b| b.layer == 0 && b.texture != 0));
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn stock_borg_textures_contribute_full_rgb_before_shading() -> anyhow::Result<()> {
        use anyhow::Context as _;
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = crate::game::Game::load(
            crate::paths(disc.into(), "../../content"),
            std::path::Path::new(&cache),
        )?;
        let mut triangles = 0;
        let mut bodies = 0;
        let mut multiple = 0;
        let mut alpha_images = 0;
        for id in &game.roster {
            let definition = game.index.borg(id)?;
            let model: super::super::Model = game
                .library
                .model(&definition.appearances[&definition.default_colour])?;
            let object = super::super::Object::fighter_data(&model, |i| i as u32 + 1);
            let mut checked = false;
            for batch in object.batches.iter().filter(|b| b.part == 0) {
                let mesh = &model.meshes[batch.mesh];
                let mat = &model.materials[mesh.material];
                let Some(layer) = mat.layers.last() else { continue };
                if layer.coordinates != TextureCoordinates::Surface
                    || layer.colour != ColourCombine::Blend
                    || layer.amount != 1.
                {
                    continue;
                }
                assert_eq!(batch.texture, layer.texture as u32 + 1, "{id}");
                if layer.alpha == AlphaCombine::Keep
                    && model.textures[layer.texture]
                        .pixels
                        .chunks_exact(4)
                        .any(|px| px[3] != 255)
                {
                    alpha_images += 1;
                }
                for (src, dst) in mesh.vertices.iter().zip(&batch.vertices) {
                    let mut rgb = Vec3::ONE;
                    if mat.is_lit && layer.target == LayerTarget::Diffuse {
                        if mat.colour_source != ColourSource::Material {
                            rgb = src.colour.truncate();
                        }
                        rgb *= 0.78 + 0.22 * src.normal.y;
                    }
                    assert_eq!(dst.colour[..3], rgb.to_array().map(|v| (v * 255.) as u8), "{id}");
                }
                checked = true;
                multiple += usize::from(mat.layers.len() > 1);
                triangles += mesh.indices.len() / 3;
            }
            bodies += usize::from(checked);
        }
        eprintln!(
            "Fighter RGB: {bodies} bodies, {triangles} triangles, {multiple} layered meshes, {alpha_images} with nonopaque alpha"
        );
        assert!(bodies > 100 && triangles > 100_000 && multiple > 0);
        Ok(())
    }
}
