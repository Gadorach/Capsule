//! The single-view battle panel uses the disc's scene pieces, digit tracks
//! and gauges. Coordinates follow battle_panel_one, including edge anchors
//! for the wider screen. Only the display thread owns the cached geometry.
use super::{Batch, Colour, Texture, effects, opengl, transform};
use crate::pipeline::panel::{Panel, Weapon};
use capsule_content::{asset::AssetReference, library::ContentLibrary};
use capsule_model::{
    material::{ColourInput, ColourSource, Recolouring, TextureLayer},
    scene::SceneFile,
};
use glam::{Affine3A, Mat4, Quat, Vec3};

const ASPECT: f32 = 960. / 544.;
const TAN: f32 = 0.2679492; // half of a 30 degree vertical field of view
const EDGE: f32 = (ASPECT - 4. / 3.) * TAN * 640.;

pub(super) struct Hud {
    _textures: Vec<Texture>,
    buttons: Texture,
    shapes: Vec<Vec<effects::Shape>>,
    arrow_sizes: [[Vec3; 61]; 2],
    batches: Vec<Batch>,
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

// Capsule's PlayStation controls name West and East with Unicode square
// and circle. The disc chambers contain baked-in letters, so make a small
// RGBA strip: a spinning rim, then the two upright Vita symbols.
fn buttons() -> Vec<u8> {
    let mut pixels = vec![0; 256 * 64 * 4];
    let cover = |distance: f32| (0.5 - distance).clamp(0., 1.);
    for y in 0..64 {
        for x in 0..64 {
            let dx = x as f32 - 31.5;
            let dy = y as f32 - 31.5;
            let radius = (dx * dx + dy * dy).sqrt();
            let edge = dx.abs().max(dy.abs());
            let offset = (y * 256 + x) * 4;
            let rim = cover(radius - 27.);
            let notch = if dy < -23. && dx.abs() < 2.5 { 0.5 } else { 1. };
            let grey = ((26. + rim * (218. - dy * 0.35)) * notch) as u8;
            pixels[offset..offset + 4].copy_from_slice(&[
                grey,
                grey,
                grey.saturating_add(3),
                (cover(radius - 29.) * 255.) as u8,
            ]);
            for (tile, distance) in [(1, (edge - 13.).abs() - 3.3), (2, (radius - 15.).abs() - 3.5)] {
                let start = offset + tile * 64 * 4;
                pixels[start..start + 4].copy_from_slice(&[15, 12, 20, (cover(distance) * 255.) as u8]);
            }
        }
    }
    pixels
}

// Bake the disc's colour equations once. Fixed-function GL then needs just
// the normal texture multiply, even for different target safety colours.
fn recolour(pixels: &mut [u8], equation: Recolouring) {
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
        24 => (2, 1.),
        48..=55 | 60 | 102 | 103 => (1, 1.),
        58 => (108, 4.),
        _ => (0, 1.),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    }
}

impl Hud {
    pub fn load(lib: &ContentLibrary) -> anyhow::Result<Self> {
        crate::game::check_memory()?;
        let key = AssetReference::whole("ckpt00_mdl.arc".to_owned().try_into()?);
        let mut scene = lib.model::<SceneFile>(&key)?;
        anyhow::ensure!(scene.pieces.len() > 103, "Incomplete single-view battle panel");
        let mut meshes = vec![Vec::new(); scene.pieces.len()];
        for (i, m) in scene.model.meshes.iter_mut().enumerate() {
            if !matches!(m.part, 0..=5 | 14..=29 | 32..=42 | 47..=58 | 60..=87 | 90..=91 | 96..=99 | 101..=103)
            {
                continue;
            }
            meshes[m.part].push(i);
            if matches!(m.part, 0 | 1 | 61..=80) {
                let mat = &mut scene.model.materials[m.material];
                mat.colour_source = ColourSource::Vertex;
                for v in &mut m.vertices {
                    let light = (v.normal.dot(Vec3::new(-0.3, 0.7, 0.64))).clamp(0., 1.);
                    let rgb = if m.part >= 61 {
                        Vec3::splat(light)
                    } else {
                        mat.ambient * 0.52 + mat.diffuse * light * 0.68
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
        for (id, parts) in meshes.iter().enumerate() {
            let (last, steps) = samples(id);
            let mut variants = Vec::new();
            if !parts.is_empty() {
                for frame in 0..=last {
                    variants.push(effects::bake(
                        &scene,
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
            _textures: textures.into_iter().map(|(_, _, t)| t).collect(),
            buttons: Texture::new(256, 64, &buttons()),
            shapes,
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
            self.batches.push(Batch::default());
        }
        let b = &mut self.batches[self.used];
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

    // Preserve painter's order. Only contiguous meshes with the same
    // texture can share a submission when depth testing is disabled.
    fn put(&mut self, id: usize, p: Vec3, look: f32, rot: Quat, scale: Vec3, paint: Option<Colour>) {
        let (last, steps) = samples(id);
        let index = ((look * steps).round() as usize).min(last);
        let Some(shape) = self.shapes[id].get(index) else {
            return;
        };
        let matrix = Affine3A::from_scale_rotation_translation(scale, rot, p);
        let ring_shade = (61..=80).contains(&id).then(|| {
            let left = (80 - id) as f32 / 19.;
            Vec3::new(0.9, 0.68, 0.).lerp(Vec3::new(0., 0.8, 0.085), left) * 155.
        });
        for surface in &shape.surfaces {
            if self.used == 0
                || self.batches[self.used - 1].texture != surface.texture
                || self.batches[self.used - 1].vertices.len() + surface.vertices.len() > u16::MAX as usize
            {
                if self.used == self.batches.len() {
                    self.batches.push(Batch::default());
                }
                let b = &mut self.batches[self.used];
                b.vertices.clear();
                b.indices.clear();
                b.texture = surface.texture;
                self.used += 1;
            }
            let b = &mut self.batches[self.used - 1];
            let base = b.vertices.len() as u16;
            b.vertices.extend(surface.vertices.iter().copied().map(|mut v| {
                v.xyz = matrix.transform_point3(v.xyz.into()).into();
                if let Some(mut rgba) = paint {
                    if let Some(shade) = ring_shade {
                        for i in 0..3 {
                            rgba[i] = (shade[i] + rgba[i] as f32 * v.colour[0] as f32 / 300.) as u8;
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
        self.reticles(p, camera);
        self.energy(p);
        if let Some((ticks, full)) = p.timer {
            self.timer(ticks, full, p.ticks);
        }
        if p.active {
            self.health(p);
            let slide = 200. * (1. - (p.ticks.min(20) as f32 / 20.));
            for (i, w) in p.weapons.iter().enumerate() {
                if w.visible {
                    self.weapon(i, w, slide, p.ticks);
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
        let banner = match (scene.outcome, scene.timing.ticks) {
            (Some(BattleOutcome::Draw), _) => Some((42, 1.)),
            (Some(_), _) => Some((41, 1.)),
            (None, 0) => Some((40, 1.)),
            (None, tick @ 1..=30) => Some((
                47,
                match tick {
                    1..=10 => tick as f32 * 0.1,
                    11 => 0.8,
                    _ => 1.,
                },
            )),
            _ => None,
        };
        if let Some((piece, size)) = banner {
            self.put(
                piece,
                Vec3::new(0., 0., -320.),
                0.,
                Quat::IDENTITY,
                Vec3::splat(size),
                None,
            );
        }
        let projection = opengl::perspective(30f32.to_radians(), ASPECT, 1., 2000.);
        unsafe { transform(projection.to_cols_array().as_ptr(), 0) }
        for b in &self.batches[..self.used] {
            b.draw();
        }
    }

    fn energy(&mut self, p: &Panel) {
        let offset = -EDGE - 240. * (1. - p.ticks.min(20) as f32 / 20.);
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

    fn health(&mut self, p: &Panel) {
        let left = p.health.left();
        let lit = left <= 0.3 && p.ticks / 8 % 2 == 0;
        let base = at(-195. - EDGE - 200. * (1. - p.ticks.min(20) as f32 / 20.), -132.);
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

    fn reticles(&mut self, p: &Panel, camera: Mat4) {
        let angle = (p.ticks % 64) as f32 * 5.625;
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
    }
}
