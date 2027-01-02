//! The single-view battle panel uses the disc's scene pieces, digit tracks
//! and gauges. Coordinates follow battle_panel_one, including edge anchors
//! for the wider screen. Only the display thread owns the cached geometry.
use super::{Batch, Colour, Texture, effects, opengl, transform};
use crate::pipeline::panel::{Panel, Weapon};
use capsule_content::{
    asset::AssetReference,
    definition::{
        battle::{BattlePlan, WaveAct},
        common::DefinitionId,
    },
    library::ContentLibrary,
};
use capsule_model::{
    light::LightKind,
    material::{ColourInput, ColourSource, Recolouring, TextureLayer},
    mesh::FaceCulling,
    scene::SceneFile,
};
use glam::{Affine3A, Mat4, Quat, Vec3};

const ASPECT: f32 = 960. / 544.;
const TAN: f32 = 0.2679492; // half of a 30 degree vertical field of view
const EDGE: f32 = (ASPECT - 4. / 3.) * TAN * 640.;

unsafe extern "C" {
    fn gauge_pass(cull: i32, write_depth: i32, clear_depth: i32);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Pass {
    cull: i32,
    write: bool,
}

impl Pass {
    fn for_surface(id: usize, surface: &effects::Surface) -> Self {
        if !matches!(id, 22 | 23 | 26 | 61..=80) {
            return Self::default();
        }
        let cull = match surface.culling {
            FaceCulling::Back => 1,
            FaceCulling::Front => -1,
            FaceCulling::None => 0,
        };
        Self {
            cull,
            write: surface.writes_depth,
        }
    }
}

#[derive(Default)]
struct Submission {
    batch: Batch,
    pass: Pass,
}

pub(super) struct Hud {
    pub(super) reserves: Option<super::screen::Pieces>,
    names: std::collections::BTreeMap<DefinitionId, super::letters::Letters>,
    _textures: Vec<Texture>,
    buttons: Texture,
    shapes: Vec<Vec<effects::Shape>>,
    pause_places: [Vec<Affine3A>; 7],
    arrow_sizes: [[Vec3; 61]; 2],
    batches: Vec<Submission>,
    light: Vec3,
    ambient: Vec3,
    used: usize,
}

fn at(x: f32, y: f32) -> Vec3 {
    Vec3::new(x, y, -640.)
}
fn rotation(degrees: f32) -> Quat {
    Quat::from_rotation_z(degrees.to_radians())
}
fn digits(value: u32) -> usize {
    value.max(1).ilog10() as usize + 1
}
fn digit(value: u32, index: usize) -> f32 {
    (value / 10u32.pow(index as u32) % 10) as f32
}

// Battle and the selector share the same rim and circle. Keep the battle
// strip small: the selector uses Cross and Triangle instead of Square.
pub(super) fn buttons() -> Vec<u8> {
    button_strip(false)
}
pub(super) fn button_strip(selector: bool) -> Vec<u8> {
    let mut pixels = vec![0; 256 * 64 * 4];
    let cover = |distance: f32| (0.5 - distance).clamp(0., 1.);
    for y in 0..64 {
        for x in 0..64 {
            let dx = x as f32 - 31.5;
            let dy = y as f32 - 31.5;
            let radius = (dx * dx + dy * dy).sqrt();
            let edge = dx.abs().max(dy.abs());
            let offset = (y * 256 + x) * 4;
            // Even the pressed menu cap is only 22 pixels across. Leave
            // more than a screen pixel of black between the two AA edges
            // so a subpixel shift can't erase the top of the outline.
            let rim = cover(radius - 25.5);
            let grey = (12. + rim * (232. - dy * 0.35)) as u8;
            pixels[offset..offset + 4].copy_from_slice(&[
                grey,
                grey,
                grey.saturating_add(3),
                (cover(radius - 30.) * 255.) as u8,
            ]);
            let west = if selector {
                ((dx.abs() - dy.abs()).abs() * std::f32::consts::FRAC_1_SQRT_2 - 3.2).max(edge - 14.)
            } else {
                (edge - 13.).abs() - 3.3
            };
            for (tile, distance) in [(1, west), (2, (radius - 15.).abs() - 3.5)] {
                let start = offset + tile * 64 * 4;
                pixels[start..start + 4].copy_from_slice(&[15, 12, 20, (cover(distance) * 255.) as u8]);
            }
            if selector {
                let distance = (dx.abs() * 0.8660254 - (dy + 17.) * 0.5).max(dy - 11.);
                let start = offset + 3 * 64 * 4;
                pixels[start..start + 4].copy_from_slice(&[
                    15,
                    12,
                    20,
                    (cover(distance.abs() - 2.8) * 255.) as u8,
                ]);
            }
        }
    }
    pixels
}

// Bake the disc's colour equations once. Fixed-function GL then needs just
// the normal texture multiply, even for different target safety colours.
pub(super) fn recolour(pixels: &mut [u8], equation: Recolouring) {
    let sample = |rgb: Vec3, alpha: f32| {
        let [a, b, t, d] = equation.inputs.map(|input| match input {
            ColourInput::Zero => Vec3::ZERO,
            ColourInput::One => Vec3::ONE,
            ColourInput::Half => Vec3::splat(0.5),
            ColourInput::Texture => rgb,
            ColourInput::TextureAlpha => Vec3::splat(alpha),
            ColourInput::Constant => equation.constant,
            ColourInput::FirstRegister => equation.registers[0],
            ColourInput::SecondRegister => equation.registers[1],
        });
        let colour = (d + (a + (b - a) * t) * equation.sign + Vec3::splat(equation.bias)) * equation.scale;
        colour.to_array().map(|v| (v * 255. + 0.5) as u8)
    };
    if equation.inputs.contains(&ColourInput::TextureAlpha) {
        for px in pixels.chunks_exact_mut(4) {
            let rgb = Vec3::new(px[0] as f32, px[1] as f32, px[2] as f32) / 255.;
            let result = sample(rgb, px[3] as f32 / 255.);
            px[..3].copy_from_slice(&result);
        }
    } else {
        let lut: [_; 256] = std::array::from_fn(|i| sample(Vec3::splat(i as f32 / 255.), 1.));
        for px in pixels.chunks_exact_mut(4) {
            for i in 0..3 {
                px[i] = lut[px[i] as usize][i];
            }
        }
    }
}

// Last sample and number of samples per animation frame. Only continuous
// gauges are quantised. Digits, label shapes and colour keys stay exact.
fn samples(piece: usize) -> (usize, f32) {
    match piece {
        2 | 4 | 16..=21 | 82 | 84 => (9, 1.),
        3 | 5 => (6, 1.),
        22 | 23 | 29 | 90 | 91 | 101 => (32, 32.),
        24 | 108 | 109 => (2, 1.),
        104 => (30, 30.),
        105 => (3, 1.),
        110 => (42, 1.),
        48..=55 | 60 | 102 | 103 => (1, 1.),
        58 => (108, 4.),
        _ => (0, 1.),
    }
}

fn used(piece: usize) -> bool {
    matches!(piece, 0..=5 | 14..=29 | 32..=42 | 47..=58 | 60..=87 | 90..=91 | 96..=99 | 101..=110 | 114..=116)
}

// effects::bake removes the root transform. The pause board's entrance
// animates that joint as well as the pieces attached to it.
fn pause_places(scene: &SceneFile) -> [Vec<Affine3A>; 7] {
    std::array::from_fn(|i| {
        let id = i + 104;
        let piece = &scene.pieces[id];
        if !matches!(id, 104 | 110) {
            return vec![piece.place()];
        }
        let (last, steps) = samples(id);
        (0..=last)
            .map(|frame| {
                let pose = piece.pose(&capsule_model::scene::PieceMoment {
                    animation: piece.animations.first().map(|a| (a, frame as f32 / steps)),
                    ..Default::default()
                });
                pose.joints.first().copied().unwrap_or_default()
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn selected_panel_preserves_every_baked_frame() -> anyhow::Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").unwrap();
        let cache = std::env::var_os("CAPSULE_CACHE").unwrap();
        let (lib, _) = crate::cache::load(
            crate::paths(disc.into(), "../../content"),
            std::path::Path::new(&cache),
        )?;
        let full = super::super::screen::scene(&lib, "ckpt00_mdl.arc")?;
        let panel = Hud::read(&lib)?;
        assert!(panel.model.byte_count() < full.model.byte_count() / 4);
        assert_eq!(pause_places(&full), pause_places(&panel));
        let map = |scene: &SceneFile| {
            let mut meshes = vec![Vec::new(); scene.pieces.len()];
            for (i, m) in scene.model.meshes.iter().enumerate() {
                meshes[m.part].push(i);
            }
            meshes
        };
        let (all, selected) = (map(&full), map(&panel));
        for id in (0..full.pieces.len()).filter(|&i| used(i)) {
            let (end, steps) = samples(id);
            for frame in 0..=end {
                let draw = |scene: &SceneFile, meshes: &[Vec<usize>]| {
                    let mut layers = vec![];
                    let shape = effects::bake(
                        scene,
                        meshes,
                        |layer| {
                            layers.push((layer.texture, layer.recolouring));
                            layers.len() as u32
                        },
                        Some(id),
                        frame as f32 / steps,
                    );
                    (layers, shape.surfaces)
                };
                let (a, b) = draw(&full, &all);
                let (x, y) = draw(&panel, &selected);
                assert_eq!((a.len(), b.len()), (x.len(), y.len()), "{id}/{frame}");
                for ((i, c), (j, d)) in a.into_iter().zip(x) {
                    assert!(
                        c == d && full.model.textures[i] == panel.model.textures[j],
                        "image {id}/{frame}"
                    );
                }
                for (s, t) in b.iter().zip(y) {
                    assert_eq!(s.indices, t.indices);
                    assert_eq!(s.pass, t.pass);
                    assert_eq!(s.vertices.len(), t.vertices.len());
                    for (v, w) in s.vertices.iter().zip(t.vertices) {
                        assert_eq!((v.xyz, v.uv, v.colour), (w.xyz, w.uv, w.colour), "{id}/{frame}");
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn reserve_panel_and_squad() -> anyhow::Result<()> {
        use anyhow::Context;
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = crate::game::Game::load(
            crate::paths(disc.into(), "../../content"),
            std::path::Path::new(&cache),
        )?;
        let scene = super::super::screen::scene(&game.library, "ckpt00_mdl.arc")?;
        for part in 114..=116 {
            assert!(
                scene
                    .model
                    .meshes
                    .iter()
                    .any(|m| m.part == part && !m.indices.is_empty())
            );
        }
        let mut choice = game.defaults();
        let single = game.start(choice, 42)?;
        assert!(super::super::World::reserve_icons(&single).is_empty());
        drop(single);
        let third = game
            .roster
            .iter()
            .position(|id| id.as_str() == "pl0600")
            .context("Third borg")?;
        choice.reserves = [Some(choice.enemy), Some(third)];
        let mut scene = game.start(choice, 42)?;
        let id = scene.player().context("Player")?;
        let icons = super::super::World::reserve_icons(&scene);
        assert_eq!(icons.len(), 3);
        let mut frame = super::super::Frame::default();
        let mut history = Default::default();
        for tick in 1..=70 {
            frame.capture(&scene, &mut history);
            let reserve = frame.panel.reserve.context("Missing selection")?;
            assert!(icons.contains(&reserve.icon.unwrap()));
            assert_eq!(reserve.arrows, tick % 70 < 50);
        }
        let original = frame.panel.reserve.unwrap().icon;
        for _ in 0..150 {
            scene.tick(Default::default())?;
        }
        scene.tick(capsule_simulation::input::UnitCommand {
            next_reserve: true,
            ..Default::default()
        })?;
        frame.capture(&scene, &mut history);
        assert_eq!(scene.battle.chosen(id), Some(1));
        assert_ne!(frame.panel.reserve.unwrap().icon, original);
        scene.local_player = scene.battle.units().map(|(id, _)| id).nth(1);
        frame.capture(&scene, &mut history);
        assert!(frame.panel.reserve.is_none());
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn pause_actors_have_visible_poses_in_the_board() -> anyhow::Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").unwrap();
        let cache = std::env::var_os("CAPSULE_CACHE").unwrap();
        let content = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
        let (lib, _) = crate::cache::load(crate::paths(disc.into(), content), std::path::Path::new(&cache))?;
        let scene = super::super::screen::scene(&lib, "ckpt00_mdl.arc")?;
        let mut meshes = vec![Vec::new(); scene.pieces.len()];
        for (i, m) in scene.model.meshes.iter().enumerate() {
            meshes[m.part].push(i);
        }
        for (i, places) in pause_places(&scene).iter().enumerate() {
            let id = 104 + i;
            let (last, steps) = samples(id);
            let pose = places.last().unwrap();
            let shape = effects::bake(&scene, &meshes, |_| 1, Some(id), last as f32 / steps);
            eprintln!(
                "Pause {id} {:?} -> {:?} layers={}",
                places[0].translation,
                pose.translation,
                shape.surfaces.len()
            );
            assert!(pose.is_finite() && pose.translation.z < -100., "pause actor {id}");
            assert!(!shape.surfaces.is_empty(), "missing pause actor {id}");
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn gauge_shells_only_cover_pixels_outside_the_solid_face() -> anyhow::Result<()> {
        use anyhow::Context;
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let content = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
        let (lib, _) = crate::cache::load(crate::paths(disc.into(), content), std::path::Path::new(&cache))?;
        let key = AssetReference::whole("ckpt00_mdl.arc".to_owned().try_into()?);
        let scene = lib.model::<SceneFile>(&key)?;
        let mut meshes = vec![Vec::new(); scene.pieces.len()];
        for (i, m) in scene.model.meshes.iter().enumerate() {
            meshes[m.part].push(i);
        }
        let solid = Pass { cull: 1, write: true };
        let outline = Pass {
            cull: -1,
            write: false,
        };
        for id in [22, 23, 26, 61, 70, 80] {
            for frame in [0., 0.5, 1.] {
                let shape = effects::bake(&scene, &meshes, |_| 1, Some(id), frame);
                let states: Vec<_> = shape.surfaces.iter().map(|s| Pass::for_surface(id, s)).collect();
                match id {
                    22 | 23 => assert_eq!(states, [solid, outline]),
                    26 => assert_eq!(
                        states,
                        [Pass {
                            cull: 1,
                            write: false
                        }]
                    ),
                    _ => assert_eq!(states, [solid]),
                }
            }
        }
        Ok(())
    }

    #[test]
    fn palette_uses_the_texture_and_preserves_its_alpha() {
        use ColourInput::*;
        let mut pixels = [0, 128, 255, 32, 255, 64, 0, 255];
        let mut equation = Recolouring {
            inputs: [Zero, Constant, Texture, Zero],
            constant: Vec3::new(1., 0.5, 0.),
            registers: [Vec3::ZERO; 2],
            sign: 1.,
            bias: 0.,
            scale: 1.,
            is_clamped: true,
        };
        recolour(&mut pixels, equation);
        assert_eq!(pixels, [0, 64, 0, 32, 255, 32, 0, 255]);
        equation.inputs = [Zero, One, TextureAlpha, Zero];
        recolour(&mut pixels, equation);
        assert_eq!(pixels, [32, 32, 32, 32, 255, 255, 255, 255]);
    }

    #[test]
    fn digit_tracks_preserve_zeroes_and_place_values() {
        assert_eq!(digits(0), 1);
        assert_eq!(digits(1000), 4);
        assert_eq!([0, 1, 2].map(|j| digit(305, j)), [5., 0., 3.]);
    }

    #[test]
    fn button_rim_has_no_radial_cut() {
        let pixels = buttons();
        for y in 0..64 {
            for x in 0..64 {
                let radius = (x as f32 - 31.5).hypot(y as f32 - 31.5);
                if (26.0..=29.5).contains(&radius) {
                    let offset = 4 * (y * 256 + x);
                    assert_eq!(&pixels[offset..offset + 4], &[12, 12, 15, 255]);
                }
            }
        }
        for row in pixels.chunks_exact(256 * 4) {
            // Moving inward from either edge may brighten the cap, but
            // must never punch a dark line through its top centre.
            for x in 1..32 {
                assert!(row[4 * x] >= row[4 * (x - 1)]);
                assert_eq!(row[4 * x], row[4 * (63 - x)]);
            }
        }
    }

    #[test]
    fn vita_buttons_have_distinct_hollow_symbols() {
        let pixels = buttons();
        let alpha = |tile: usize, x: usize, y: usize| pixels[4 * (y * 256 + tile * 64 + x) + 3];
        assert_eq!(alpha(0, 0, 0), 0);
        assert_eq!(alpha(0, 32, 32), 255);
        for i in [1, 2] {
            assert_eq!(alpha(i, 32, 32), 0);
            assert_eq!(alpha(i, 46, 32), 255);
        }
        assert_eq!(alpha(1, 46, 46), 255);
        assert_eq!(alpha(2, 46, 46), 0);
        let menu = button_strip(true);
        for y in 0..64 {
            let start = y * 256 * 4;
            for tile in [0, 2] {
                let at = start + tile * 64 * 4;
                assert_eq!(&menu[at..at + 256], &pixels[at..at + 256]);
            }
        }
        let ink = |tile: usize, x: usize, y: usize| menu[4 * (y * 256 + tile * 64 + x) + 3];
        assert_eq!(ink(1, 32, 32), 255); // Cross
        assert_eq!(ink(1, 45, 32), 0);
        assert_eq!(ink(3, 32, 32), 0); // Triangle
        assert_eq!(ink(3, 32, 43), 255);
    }
}

impl Hud {
    // Use the chosen ally and the commanders who can enter later. Bake the
    // labels before combat; a lock change must never reopen the text archive.
    pub(super) fn load_names(
        &mut self,
        lib: &ContentLibrary,
        battle: &capsule_simulation::battle::Battle,
        mission: Option<&BattlePlan>,
        force: Option<&str>,
    ) -> anyhow::Result<Option<super::letters::Letters>> {
        let present = battle.units().filter_map(|(_, u)| u.spawn().commander.as_ref());
        let later = mission
            .into_iter()
            .flat_map(|p| &p.teams)
            .flat_map(|t| t.waves.iter().flatten())
            .filter_map(|step| match &step.act {
                WaveAct::Send(u) => u.commander.as_ref(),
                _ => None,
            });
        let Some(palette) = lib.palettes.values().next() else {
            return Ok(None);
        };
        let mut names = present
            .chain(later)
            .filter_map(|id| {
                let name = lib.commanders.get(id)?.name.in_languages(["en"])?;
                (!name.is_empty()).then_some((id, name))
            })
            .peekable();
        let force = force.filter(|name| !name.is_empty());
        if names.peek().is_none() && force.is_none() {
            return Ok(None);
        }
        crate::game::check_memory()?;
        let file: capsule_model::text::TextFile = lib
            .assets
            .decode(&AssetReference::whole("msg00.mdt".to_owned().try_into()?))?;
        let write = |name: &str, ink| {
            super::letters::Letters::new(&file, palette, &file.write(name), lib.letter_width, ink)
        };
        for (id, name) in names {
            self.names.entry(id.clone()).or_insert_with(|| write(name, 0));
        }
        Ok(force.map(|name| write(name, 2)))
    }

    pub fn read(lib: &ContentLibrary) -> anyhow::Result<SceneFile> {
        crate::game::check_memory()?;
        let pieces = (0..=116).filter(|&id| used(id)).collect();
        super::screen::selected_scene(lib, "ckpt00_mdl.arc", &pieces)
    }

    pub fn bake(
        scene: &mut SceneFile,
        mut refresh: impl FnMut() -> anyhow::Result<()>,
    ) -> anyhow::Result<Self> {
        anyhow::ensure!(scene.pieces.len() > 116, "Incomplete single-view battle panel");
        let ambient = scene
            .model
            .lights
            .iter()
            .find(|l| matches!(l.kind, LightKind::Ambient))
            .map_or(Vec3::splat(0.7), |l| l.colour);
        let light = scene
            .model
            .lights
            .iter()
            .filter_map(|l| match l.kind {
                LightKind::Directional { towards } => Some(towards),
                _ => None,
            })
            .nth(1)
            .unwrap_or(Vec3::new(-0.48, 0.65, 0.59));
        let mut meshes = vec![Vec::new(); scene.pieces.len()];
        for (i, m) in scene.model.meshes.iter_mut().enumerate() {
            if !used(m.part) {
                continue;
            }
            meshes[m.part].push(i);
            if matches!(m.part, 0 | 1 | 61..=80) {
                let mat = &mut scene.model.materials[m.material];
                mat.colour_source = ColourSource::Vertex;
                let local = scene.pieces[m.part].place().inverse();
                for v in &mut m.vertices {
                    let rgb = if m.part >= 61 {
                        // The ring is painted at draw time. Pack its local normal
                        // in the unused RGB channels so the two spinning halves
                        // are lit consistently, including the inside edge.
                        local.transform_vector3(v.normal).normalize_or_zero() * 0.5 + Vec3::splat(0.5)
                    } else {
                        mat.ambient * 0.52 + mat.diffuse * v.normal.dot(light).max(0.) * 0.68
                    };
                    v.colour = rgb.extend(v.colour.w);
                }
            }
        }
        let mut textures: Vec<(usize, Option<Recolouring>, Texture)> = Vec::new();
        let mut upload = |layer: &TextureLayer| {
            if let Some((_, _, t)) = textures
                .iter()
                .find(|(i, c, _)| *i == layer.texture && *c == layer.recolouring)
            {
                return t.0;
            }
            let Some(t) = scene.model.textures.get(layer.texture) else {
                return 0;
            };
            let mut changed;
            let pixels = if let Some(eq) = layer.recolouring {
                changed = t.pixels.clone();
                recolour(&mut changed, eq);
                &changed
            } else {
                &t.pixels
            };
            let texture = Texture::new(t.width, t.height, pixels);
            let id = texture.0;
            textures.push((layer.texture, layer.recolouring, texture));
            id
        };
        let mut shapes = Vec::with_capacity(meshes.len());
        let mut last_refresh = crate::diagnostics::micros();
        for (id, parts) in meshes.iter().enumerate() {
            let (last, steps) = samples(id);
            let mut variants = Vec::new();
            if !parts.is_empty() {
                for frame in 0..=last {
                    if crate::diagnostics::micros() - last_refresh >= 12_000 {
                        refresh()?;
                        last_refresh = crate::diagnostics::micros();
                    }
                    variants.push(effects::bake(
                        scene,
                        &meshes,
                        &mut upload,
                        Some(id),
                        frame as f32 / steps,
                    ));
                }
            }
            shapes.push(variants);
        }
        let arrow_sizes = std::array::from_fn(|i| {
            std::array::from_fn(|frame| {
                scene.pieces[38 + i]
                    .animations
                    .first()
                    .and_then(|a| a.joints.get(&0))
                    .map_or(Vec3::ONE, |j| j.scale.sample(frame as f32, Vec3::ONE))
            })
        });
        checkpoint!(
            "Battle panel: {} textures, {} shapes",
            textures.len(),
            shapes.iter().map(Vec::len).sum::<usize>()
        );
        Ok(Self {
            reserves: None,
            names: Default::default(),
            _textures: textures.into_iter().map(|(_, _, t)| t).collect(),
            buttons: Texture::new(256, 64, &buttons()),
            ambient,
            light,
            shapes,
            pause_places: pause_places(scene),
            arrow_sizes,
            batches: Vec::new(),
            used: 0,
        })
    }

    fn piece(&mut self, id: usize, p: Vec3, look: f32) {
        self.put(id, p, look, Quat::IDENTITY, Vec3::ONE, None);
    }

    fn button(&mut self, slot: usize, place: Vec3, angle: f32) {
        if self.used == self.batches.len() {
            self.batches.push(Submission::default());
        }
        self.batches[self.used].pass = Pass::default();
        let b = &mut self.batches[self.used].batch;
        self.used += 1;
        b.vertices.clear();
        b.indices.clear();
        b.texture = self.buttons.0;
        for (tile, turn) in [(0, rotation(angle)), (slot + 1, Quat::IDENTITY)] {
            let start = b.vertices.len();
            b.quad(
                [-10., 10., 20., -20.],
                [tile as f32 * 0.25, 0., 0.25, 1.],
                [255; 4],
            );
            for v in &mut b.vertices[start..] {
                v.xyz = (place + turn * Vec3::from(v.xyz)).into();
            }
        }
    }

    // Keep flat layers in painter's order and isolate each gauge depth state.
    fn put(&mut self, id: usize, p: Vec3, look: f32, rot: Quat, scale: Vec3, paint: Option<Colour>) {
        let (last, steps) = samples(id);
        let index = ((look * steps).round() as usize).min(last);
        let Some(shape) = self.shapes[id].get(index) else {
            return;
        };
        let matrix = Affine3A::from_scale_rotation_translation(scale, rot, p);
        let ring_light = (61..=80).contains(&id).then(|| {
            let left = (80 - id) as f32 / 19.;
            let shade = Vec3::new(0.9, 0.68, 0.).lerp(Vec3::new(0., 0.8, 0.085), left) * self.ambient;
            (shade, rot.conjugate() * self.light)
        });
        for surface in &shape.surfaces {
            let pass = Pass::for_surface(id, surface);
            if self.used == 0
                || self.batches[self.used - 1].pass != pass
                || self.batches[self.used - 1].batch.texture != surface.texture
                || self.batches[self.used - 1].batch.vertices.len() + surface.vertices.len()
                    > u16::MAX as usize
            {
                if self.used == self.batches.len() {
                    self.batches.push(Submission::default());
                }
                self.batches[self.used].pass = pass;
                let b = &mut self.batches[self.used].batch;
                b.vertices.clear();
                b.indices.clear();
                b.texture = surface.texture;
                self.used += 1;
            }
            let b = &mut self.batches[self.used - 1].batch;
            let base = b.vertices.len() as u16;
            b.vertices.extend(surface.vertices.iter().copied().map(|mut v| {
                v.xyz = matrix.transform_point3(v.xyz.into()).into();
                if let Some(mut rgba) = paint {
                    if let Some((shade, light)) = ring_light {
                        let [x, y, z, _] = v.colour;
                        let normal = Vec3::new(x as f32, y as f32, z as f32) * (2. / 255.) - Vec3::ONE;
                        let light = (shade + Vec3::splat(light.dot(normal).max(0.))).min(Vec3::ONE);
                        for i in 0..3 {
                            rgba[i] = (rgba[i] as f32 * light[i]) as u8;
                        }
                    }
                    rgba[3] = (rgba[3] as u16 * v.colour[3] as u16 / 255) as u8;
                    v.colour = rgba;
                }
                v
            }));
            b.indices.extend(surface.indices.iter().map(|i| base + *i));
        }
    }

    pub fn draw(&mut self, scene: &super::Frame, camera: Mat4) {
        use capsule_simulation::battle::BattleOutcome;
        let p = &scene.panel;
        self.used = 0;
        let slide = 1. - p.ticks.min(20) as f32 / 20.;
        if scene.opening.playing()
            && let Some(point) = self.reticles(p, camera)
            && let Some(name) = scene.target_commander.as_ref().and_then(|id| self.names.get(id))
        {
            self.submit();
            self.used = 0;
            // battle_reticle.rhai writes in the original 640 by 448 flat
            // layer. Preserve its independent vertical scale on the Vita.
            let x = 544. / 480.;
            let y = 544. / 448.;
            name.draw(
                usize::MAX,
                [480. + (point.x + 44.) * x, 272. - point.y * x - 63.4 * y],
                0.7666667 * x,
                16.8 * x,
            );
        }
        self.energy(p, slide);
        if let Some((ticks, full)) = p.timer {
            self.timer(ticks, full, p.ticks);
        }
        if p.active {
            if let Some(reserve) = p.reserve {
                let centre = at(59. + EDGE, 131.6);
                self.piece(114, centre - Vec3::Z * 0.5, 0.);
                if let Some(icon) = reserve.icon
                    && let Some(icons) = &self.reserves
                {
                    self.submit();
                    self.used = 0;
                    let place = Affine3A::from_translation(at(59. + EDGE, 117.))
                        * Affine3A::from_scale(Vec3::new(0.6, 0.6, 1.));
                    icons.draw(
                        icon,
                        0,
                        place,
                        opengl::perspective(30f32.to_radians(), ASPECT, 100., 2000.),
                        false,
                    );
                }
                self.piece(115, centre + Vec3::Z * 0.5, 0.);
                if reserve.arrows {
                    self.piece(116, centre + Vec3::Z * 0.5, 0.);
                }
            }
            self.health(p, slide);
            for (i, w) in p.weapons.iter().enumerate() {
                if w.visible {
                    self.weapon(i, w, 200. * slide, p.ticks);
                }
                if p.alerts[i] > 0 {
                    let place = at(16., -94. - 34. * i as f32);
                    let look = ((60 - p.alerts[i]) / 8 % 2) as f32;
                    self.piece(60, place, look);
                    self.piece(102 + i, place - Vec3::X * 62.5, look);
                }
            }
            self.boost(p);
            self.threats(p);
            self.combo(p);
            let wheel = at(118. + EDGE, 131.5);
            self.put(57, wheel, 0., rotation(p.wheel), Vec3::ONE, None);
            let fill = if p.burst >= 1. {
                20. + (p.ticks % 70) as f32 * 0.1
            } else {
                19. * p.burst
            };
            self.piece(58, wheel, fill);
        }
        use crate::game::Opening;
        let banner = match (scene.outcome, scene.opening) {
            (Some(_), _) if p.finish_ticks < 90 => Some((41, p.finish_ticks + 1)),
            (Some(BattleOutcome::Draw), _) if p.timer.is_some_and(|(left, _)| left == 0) => {
                Some((42, p.finish_ticks - 89))
            }
            (None, Opening::Ready(age)) => Some((40, age)),
            (None, Opening::Playing(start)) => {
                let age = scene.timing.ticks.saturating_sub(start);
                (1..=30).contains(&age).then_some((47, age as u32))
            }
            _ => None,
        };
        if let Some((piece, tick)) = banner {
            let size = match tick {
                1..=10 => tick as f32 * 0.1,
                11 => 0.8,
                _ => 1.,
            };
            self.put(
                piece,
                Vec3::new(0., 0., -320.),
                0.,
                Quat::IDENTITY,
                Vec3::splat(size),
                None,
            );
        }
        self.submit();
    }

    pub fn pause(&mut self, tick: u32, port: usize, choice: usize, accepted: Option<u32>) {
        self.used = 0;
        let ready = tick > 30;
        for id in [104, 110, 106, 107, 105, 108, 109] {
            let places = &self.pause_places[id - 104];
            let root = places[(tick as usize).min(places.len() - 1)];
            if root.matrix3.determinant().abs() < 1e-9 {
                continue;
            }
            let (mut scale, mut turn, mut place) = root.to_scale_rotation_translation();
            let look = match id {
                104 => {
                    scale.x *= ASPECT / (4. / 3.);
                    tick.min(30) as f32 / 30.
                }
                110 => tick.min(42) as f32,
                106 | 107 if !ready => continue,
                106 | 107 => {
                    place.y = if choice == 0 { 4. } else { -10. };
                    if id == 107 {
                        turn *= rotation(-1.40625 * (tick - 30) as f32);
                    }
                    0.
                }
                _ => {
                    let age = tick.saturating_sub(if id == 105 { 8 } else { 16 });
                    if age == 0 {
                        continue;
                    }
                    scale.y *= age.min(8) as f32 / 8.;
                    if id == 105 {
                        port as f32
                    } else if id != 108 + choice {
                        2.
                    } else if accepted.is_some_and(|age| (60 - age.min(60)) / 4 % 2 == 1) {
                        1.
                    } else {
                        0.
                    }
                }
            };
            self.put(id, place, look, turn, scale, None);
        }
        self.submit();
    }

    fn submit(&self) {
        let projection = opengl::perspective(30f32.to_radians(), ASPECT, 100., 2000.);
        unsafe { transform(projection.to_cols_array().as_ptr(), 0) }
        let mut current = Pass::default();
        let mut clear = true;
        for submission in &self.batches[..self.used] {
            let pass = submission.pass;
            if current != pass {
                unsafe { gauge_pass(pass.cull, i32::from(pass.write), i32::from(clear)) }
                clear = false;
                current = pass;
            }
            submission.batch.draw();
        }
        if current != Pass::default() {
            unsafe { gauge_pass(0, 0, 0) }
        }
    }

    fn energy(&mut self, p: &Panel, slide: f32) {
        let offset = -EDGE - 240. * slide;
        self.piece(87, at(-117.5 + offset, 133.), 0.);
        for (i, m) in p.energy.iter().enumerate() {
            if m.maximum <= 0. {
                continue;
            }
            let (x, y, dy, sign, from) = if i == 0 {
                (-170., 140., 156.6287, 1., -46.5219)
            } else {
                (-65., 126., 109.7442, -1., 37.3768)
            };
            let base = at(x + offset, y);
            let left = m.left();
            let shown = (m.shown as f32 / m.maximum).clamp(0., 1.);
            if left > 0.01 {
                self.put(i, base, 0., Quat::IDENTITY, Vec3::new(left, 1., 1.), None);
            }
            if shown > left {
                self.put(
                    i,
                    base + Vec3::X * sign * 150. * left,
                    0.,
                    Quat::IDENTITY,
                    Vec3::new(shown - left, 1., 1.),
                    Some([255, 234, 0, 255]),
                );
            }
            let mut label = at(base.x + sign * 150. * shown, dy);
            let n = digits(m.shown).min(6);
            self.piece(3 + i * 2, label, n as f32);
            label.x += from + if i == 1 { 8.2152 * n as f32 } else { 0. };
            for j in 0..n {
                self.piece(2 + i * 2, label, digit(m.shown, j));
                label.x -= 8.2152;
            }
        }
    }

    fn health(&mut self, p: &Panel, slide: f32) {
        let left = p.health.left();
        let lit = left <= 0.3 && p.ticks / 8 % 2 == 0;
        let base = at(-195. - EDGE - 200. * slide, -132.);
        let turn = Quat::from_rotation_y(-10f32.to_radians());
        self.put(
            25,
            base,
            0.,
            turn,
            Vec3::ONE,
            Some(if lit { [255, 25, 0, 204] } else { [0, 0, 0, 84] }),
        );
        self.put(
            26,
            base,
            0.,
            turn,
            Vec3::ONE,
            Some([(255. * (1. - left)) as u8, (25. * (1. - left)) as u8, 0, 255]),
        );
        if left > 0. {
            let colour = Vec3::new(1., 0.9, 0.).lerp(Vec3::new(0.66, 1., 0.587), left);
            for angle in [p.spin, p.spin + 180.] {
                self.put(
                    80 - (19. * left) as usize,
                    base,
                    0.,
                    turn * Quat::from_rotation_x(angle.to_radians()),
                    Vec3::ONE,
                    Some(colour.extend(1.).to_array().map(|x| (x * 255.) as u8)),
                );
            }
        }
        let value = p.health.shown.min(9999);
        let n = digits(value);
        for (j, (x, y)) in [(9.089, 0.), (26.893, 1.458), (43.394, -1.25), (59.895, 1.458)]
            .into_iter()
            .take(n)
            .enumerate()
        {
            self.put(
                18 + usize::from(j > 0) + 2 * usize::from(lit),
                base + Vec3::new(x, y, 0.1),
                digit(value, n - 1 - j),
                turn,
                Vec3::ONE,
                None,
            );
        }
    }

    fn weapon(&mut self, i: usize, w: &Weapon, slide: f32, tick: u32) {
        let rot = rotation(-22.5);
        let origin = if i == 0 {
            at(178. + EDGE, -139.)
        } else {
            at(199. + EDGE, -88.5)
        };
        let pos = |x, y| origin + rot * Vec3::new(x + slide, y, 0.);
        let base = pos(0., 0.);
        let counted = w.count.is_some();
        let dark = w.empty_ticks / 16 % 2 != 0;
        let back = if w.empty_ticks > 0 && !dark {
            [255, 26, 0, 255]
        } else {
            [0, 0, 0, 102]
        };
        self.put(27 + usize::from(counted), base, 0., rot, Vec3::ONE, Some(back));
        let label = match (counted, w.charge.is_some()) {
            (true, true) => 97,
            (false, true) => 98,
            _ => 96,
        };
        self.put(label, base, 0., rot, Vec3::ONE, None);
        if let Some(count) = w.count {
            self.put(if dark { 101 } else { 29 }, base, w.used, rot, Vec3::ONE, None);
            for j in 0..digits(count).min(3) {
                self.put(
                    if dark { 21 } else { 19 },
                    pos(-35. - 17. * j as f32, 7.6458),
                    digit(count, j),
                    rot,
                    Vec3::ONE,
                    None,
                );
            }
        }
        self.button(i, base, w.angle);
        if let Some(charge) = w.charge {
            self.put(if counted { 90 } else { 91 }, base, charge, rot, Vec3::ONE, None);
            if charge > 0. {
                self.put(99, base, 0., rot, Vec3::ONE, None);
            }
            if charge >= 1. {
                let size = 1.5 + 0.5 * ((tick % 60) as f32 * 6.).to_radians().cos();
                let mark = if counted {
                    pos(-31.6959, -20.6045)
                } else {
                    pos(-30.6566, -6.5598)
                };
                self.put(24, mark, 2. - (tick / 4 % 2) as f32, rot, Vec3::splat(size), None);
            }
        }
    }

    fn timer(&mut self, ticks: u32, full: u32, age: u32) {
        let shown = if age < 80 {
            (full / 80 + 1).saturating_mul(age).min(full)
        } else {
            ticks
        };
        let seconds = (shown / 60).min(999);
        let lit = age >= 80 && seconds < 30 && age / 8 % 2 == 1;
        let base = at(-198. - EDGE, 72.868);
        self.put(
            14,
            base,
            0.,
            Quat::IDENTITY,
            Vec3::splat(0.95),
            Some(if lit { [255, 25, 0, 204] } else { [0, 0, 0, 84] }),
        );
        self.put(
            15,
            base,
            0.,
            rotation(360. * (1. - shown as f32 / full.max(1) as f32)),
            Vec3::ONE,
            None,
        );
        let n = digits(seconds);
        for j in 0..n {
            let x = [-195.52, -201.014, -206.832][n - 1] + 13.1 * j as f32;
            self.put(
                16 + usize::from(j > 0) + 4 * usize::from(lit),
                at(x - EDGE, [72.07, 73.42, 71.08][j]),
                digit(seconds, n - 1 - j),
                Quat::IDENTITY,
                Vec3::splat(0.8),
                None,
            );
        }
    }

    fn boost(&mut self, p: &Panel) {
        let (max, used, fade) = p.jumps;
        if let Some(used) = p.boost {
            if used > 0. {
                self.piece(22, at(0., -146.), used);
            }
        } else if used > 0 {
            let left = max.saturating_sub(used);
            for i in 0..max.min(24) {
                let x = (i as f32 - (max as f32 - 1.) * 0.5) * 19.0054 - 1.7315;
                let (y, angle) = if i % 2 == 0 {
                    (-139.538, -24.)
                } else {
                    (-148., 24.)
                };
                let look = if i == left {
                    1. - fade as f32 / 30.
                } else {
                    u8::from(i > left) as f32
                };
                self.put(23, at(x, y), look, rotation(angle), Vec3::ONE, None);
            }
        }
    }

    fn combo(&mut self, p: &Panel) {
        for (row, &(count, wait)) in p.combos.iter().enumerate() {
            if count == 0 {
                continue;
            }
            let base = at(200.93 + EDGE, 57.428);
            let n = digits(count);
            self.piece(83 + row * 2, base - Vec3::Y * 29.108 * row as f32, 0.);
            if row == 1 {
                self.piece(
                    86,
                    base + Vec3::new(-48.9025 - 15.5731 * (n - 1) as f32, -29.108, 0.),
                    0.,
                );
            }
            for j in 0..n {
                let x = if row == 0 {
                    -30.302 - 22.158 * j as f32
                } else {
                    -22.546 - 15.573 * j as f32
                };
                let shake = if wait > 52 {
                    [8., -8., 4., -4.][wait as usize % 4]
                } else {
                    0.
                };
                let y = if row == 0 { 8.6446 } else { -23.9203 };
                self.piece(
                    82 + row * 2,
                    base + Vec3::new(x, y + if j % 2 == 0 { shake } else { -shake }, 0.),
                    digit(count, j),
                );
            }
        }
    }

    fn threats(&mut self, p: &Panel) {
        for (i, t) in p.threats.iter().enumerate() {
            if t.kind == 0 {
                continue;
            }
            let turn = match i {
                2 => rotation(90.),
                3 => Quat::from_rotation_y(std::f32::consts::PI),
                _ => Quat::IDENTITY,
            };
            if t.kind == 2 {
                let place = [
                    at(0., 134.2),
                    at(-219.5 - EDGE, 9.5),
                    at(0., -155.24),
                    at(219.5 + EDGE, 9.5),
                ][i];
                let size = Vec3::splat(1.05 + 0.05 * ((p.ticks % 16) as f32 * 22.5).to_radians().sin());
                self.put(if i == 0 { 33 } else { 36 }, place, 0., turn, size, None);
                self.put(
                    [32, 34, 35, 34][i],
                    place,
                    0.,
                    if i == 3 { turn } else { Quat::IDENTITY },
                    size,
                    None,
                );
            } else {
                let place = [
                    at(0., 134.2),
                    at(-214. - EDGE, 9.5),
                    at(0., -151.378),
                    at(214. + EDGE, 9.5),
                ][i];
                let id = if i == 0 { 39 } else { 38 };
                let size = self.arrow_sizes[id - 38][t.age.min(60) as usize];
                self.put(id, place, 0., turn, size, None);
                if t.age >= 16 {
                    let point = [
                        at(0., 134.2),
                        at(-182.437 - EDGE, 9.5),
                        at(0., -121.293),
                        at(182.437 + EDGE, 9.5),
                    ][i];
                    self.put(
                        37,
                        point,
                        0.,
                        Quat::IDENTITY,
                        Vec3::splat(if i == 0 { 0.7 } else { 1. }),
                        None,
                    );
                }
            }
        }
    }

    fn reticles(&mut self, p: &Panel, camera: Mat4) -> Option<Vec3> {
        let angle = (p.ticks % 64) as f32 * 5.625;
        let mut target = None;
        for mark in &p.marks {
            let clip = camera * mark.point.extend(1.);
            if clip.w <= 0. || clip.x.abs() > clip.w || clip.y.abs() > clip.w {
                continue;
            }
            let point = Vec3::new(
                clip.x / clip.w * 240. * ASPECT,
                clip.y / clip.w * 240.,
                -240. / TAN,
            );
            let turn = match mark.piece {
                55 | 56 => Quat::IDENTITY,
                53 | 54 => rotation(-angle),
                _ => rotation(angle),
            };
            let look = u8::from(mark.safe) as f32;
            self.put(mark.piece, point, look, turn, Vec3::ONE, None);
            if mark.near {
                self.put(50, point, look, turn, Vec3::ONE, None);
            }
            if let Some(left) = mark.health {
                target = Some(point);
                let pos = point + Vec3::new(40., 40. / 0.9333333, 0.);
                for (width, colour) in [(1., [255, 0, 0, 255]), (left, [0, 255, 0, 255])] {
                    self.put(
                        81,
                        pos,
                        0.,
                        Quat::IDENTITY,
                        Vec3::new(width, 1. / 0.9333333, 1.),
                        Some(colour),
                    );
                }
            }
        }
        target
    }
}
